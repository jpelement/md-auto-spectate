use std::fs;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::detector::{ContentRect, Frame};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Encode a normalized sub-rectangle of `frame` as a 24-bit BMP with 3x bilinear upscale
/// and generous padding so Windows.Media.Ocr handles short Japanese names reliably.
fn write_crop_bmp(
    frame: &Frame,
    rect: &ContentRect,
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
    invert: bool,
    path: &Path,
) -> std::io::Result<()> {
    let sx0 = (rect.x + x0 * rect.w).round().clamp(0.0, frame.width.saturating_sub(1) as f64) as usize;
    let sy0 = (rect.y + y0 * rect.h).round().clamp(0.0, frame.height.saturating_sub(1) as f64) as usize;
    let sx1 = (rect.x + x1 * rect.w).round().clamp((sx0 + 1) as f64, frame.width as f64) as usize;
    let sy1 = (rect.y + y1 * rect.h).round().clamp((sy0 + 1) as f64, frame.height as f64) as usize;
    let cw = (sx1 - sx0).max(2);
    let ch = (sy1 - sy0).max(2);

    // Upscale target: aim for ~3x on 1024x576, capped so 4K captures stay fast
    let scale = if ch >= 90 { 2usize } else if ch >= 55 { 2usize } else { 3usize };
    let pad = 28usize;
    let ow = cw * scale + pad * 2;
    let oh = ch * scale + pad * 2;

    let bg_val: u8 = if invert { 255 } else { 20 };

    // 24-bit BMP rows are padded to 4-byte boundaries, stored bottom-up
    let row_stride = (ow * 3 + 3) & !3;
    let img_size = row_stride * oh;
    let file_size = 54 + img_size;
    let mut buf = vec![0u8; file_size];

    // BITMAPFILEHEADER (14 bytes)
    buf[0..2].copy_from_slice(b"BM");
    buf[2..6].copy_from_slice(&(file_size as u32).to_le_bytes());
    buf[10..14].copy_from_slice(&54u32.to_le_bytes());
    // BITMAPINFOHEADER (40 bytes)
    buf[14..18].copy_from_slice(&40u32.to_le_bytes());
    buf[18..22].copy_from_slice(&(ow as i32).to_le_bytes());
    buf[22..26].copy_from_slice(&(oh as i32).to_le_bytes());
    buf[26..28].copy_from_slice(&1u16.to_le_bytes());
    buf[28..30].copy_from_slice(&24u16.to_le_bytes());
    buf[34..38].copy_from_slice(&(img_size as u32).to_le_bytes());

    let sample_luma = |fx: f64, fy: f64| -> f64 {
        let px0 = fx.floor().clamp(0.0, (cw - 1) as f64) as usize;
        let py0 = fy.floor().clamp(0.0, (ch - 1) as f64) as usize;
        let px1 = (px0 + 1).min(cw - 1);
        let py1 = (py0 + 1).min(ch - 1);
        let tx = (fx - px0 as f64).clamp(0.0, 1.0);
        let ty = (fy - py0 as f64).clamp(0.0, 1.0);

        let l = |cx: usize, cy: usize| -> f64 {
            let (r, g, b) = frame.pixel_rgb(sx0 + cx, sy0 + cy);
            (r as f64 + g as f64 + b as f64) / 3.0
        };
        let top = l(px0, py0) * (1.0 - tx) + l(px1, py0) * tx;
        let bot = l(px0, py1) * (1.0 - tx) + l(px1, py1) * tx;
        top * (1.0 - ty) + bot * ty
    };

    for oy in 0..oh {
        let bmp_row = oh - 1 - oy; // bottom-up
        let row_off = 54 + bmp_row * row_stride;
        for ox in 0..ow {
            let val = if oy < pad || oy >= pad + ch * scale || ox < pad || ox >= pad + cw * scale {
                bg_val
            } else {
                let fy = ((oy - pad) as f64 + 0.5) / scale as f64 - 0.5;
                let fx = ((ox - pad) as f64 + 0.5) / scale as f64 - 0.5;
                let lum = sample_luma(fx, fy);
                if invert {
                    // Contrast-stretch white text on dark bg -> crisp dark text on white bg
                    (255.0 - (lum - 55.0) * (255.0 / 160.0)).clamp(0.0, 255.0) as u8
                } else {
                    lum.clamp(0.0, 255.0) as u8
                }
            };
            let p = row_off + ox * 3;
            buf[p] = val;
            buf[p + 1] = val;
            buf[p + 2] = val;
        }
    }

    fs::write(path, &buf)
}

struct TempFileGuard(Vec<PathBuf>);
impl Drop for TempFileGuard {
    fn drop(&mut self) {
        for p in &self.0 {
            let _ = fs::remove_file(p);
        }
    }
}

/// Recognize friend names for the given normalized row y-ranges `(y0, y1)` using built-in
/// Windows.Media.Ocr (`ja` preferred, fallback to user profile language).
/// Returns one cleaned String per row in the same order.
pub fn recognize_friend_names(
    frame: &Frame,
    rect: &ContentRect,
    rows: &[(f64, f64)],
) -> Result<Vec<String>, String> {
    if rows.is_empty() {
        return Ok(Vec::new());
    }

    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let pid = std::process::id();
    let dir = std::env::temp_dir().join(format!("md_ocr_{}_{}", pid, ts));
    fs::create_dir_all(&dir).map_err(|e| format!("一時フォルダ作成失敗: {}", e))?;

    let mut guard = TempFileGuard(Vec::new());
    let mut norm_paths = Vec::with_capacity(rows.len());
    let mut inv_paths = Vec::with_capacity(rows.len());

    for (i, &(y0, y1)) in rows.iter().enumerate() {
        let p_norm = dir.join(format!("r{}_n.bmp", i));
        let p_inv = dir.join(format!("r{}_i.bmp", i));
        write_crop_bmp(frame, rect, 0.636, y0, 0.862, y1, false, &p_norm)
            .map_err(|e| format!("BMP保存失敗: {}", e))?;
        write_crop_bmp(frame, rect, 0.636, y0, 0.862, y1, true, &p_inv)
            .map_err(|e| format!("反転BMP保存失敗: {}", e))?;
        guard.0.push(p_norm.clone());
        guard.0.push(p_inv.clone());
        norm_paths.push(p_norm);
        inv_paths.push(p_inv);
    }

    let mut pairs_ps = String::new();
    for (p_n, p_i) in norm_paths.iter().zip(inv_paths.iter()) {
        let sn = p_n.to_string_lossy().replace('\'', "''");
        let si = p_i.to_string_lossy().replace('\'', "''");
        pairs_ps.push_str(&format!("@('{}','{}'),", sn, si));
    }

    let script = format!(
        r#"[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
Add-Type -AssemblyName System.Runtime.WindowsRuntime
$null = [Windows.Media.Ocr.OcrEngine, Windows.Foundation, ContentType=WindowsRuntime]
$null = [Windows.Graphics.Imaging.BitmapDecoder, Windows.Foundation, ContentType=WindowsRuntime]
$null = [Windows.Storage.StorageFile, Windows.Foundation, ContentType=WindowsRuntime]
$null = [Windows.Globalization.Language, Windows.Foundation, ContentType=WindowsRuntime]
$asTaskGeneric = ([System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object {{ $_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -like 'IAsyncOperation*' }})[0]
function Await($op, $t) {{ $t2 = $asTaskGeneric.MakeGenericMethod($t).Invoke($null, @($op)); $t2.Wait(-1) | Out-Null; $t2.Result }}
$ocr = $null
try {{ $ocr = [Windows.Media.Ocr.OcrEngine]::TryCreateFromLanguage([Windows.Globalization.Language]::new('ja')) }} catch {{}}
if (-not $ocr) {{ $ocr = [Windows.Media.Ocr.OcrEngine]::TryCreateFromUserProfileLanguages() }}
if (-not $ocr) {{ Write-Error 'OCR_UNAVAILABLE'; exit 2 }}
function RunOcr($p) {{
    $sf = Await ([Windows.Storage.StorageFile]::GetFileFromPathAsync($p)) ([Windows.Storage.StorageFile])
    $st = Await ($sf.OpenAsync([Windows.Storage.FileAccessMode]::Read)) ([Windows.Storage.Streams.IRandomAccessStream])
    try {{
        $dec = Await ([Windows.Graphics.Imaging.BitmapDecoder]::CreateAsync($st)) ([Windows.Graphics.Imaging.BitmapDecoder])
        $bmp = Await ($dec.GetSoftwareBitmapAsync()) ([Windows.Graphics.Imaging.SoftwareBitmap])
        $res = Await ($ocr.RecognizeAsync($bmp)) ([Windows.Media.Ocr.OcrResult])
        return ($res.Text -replace '\s+', '')
    }} finally {{
        $st.Dispose()
    }}
}}
$pairs = @({})
foreach ($pair in $pairs) {{
    $t = RunOcr $pair[0]
    if ([string]::IsNullOrWhiteSpace($t)) {{ $t = RunOcr $pair[1] }}
    Write-Output ("ROW:" + $t)
}}"#,
        pairs_ps.trim_end_matches(',')
    );

    let output = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", &script])
        .creation_flags(CREATE_NO_WINDOW)
        .output();

    // Ensure temp files & folder are cleaned up
    drop(guard);
    let _ = fs::remove_dir(&dir);

    let output = output.map_err(|e| format!("PowerShell OCR起動失敗: {}", e))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        if stderr.contains("OCR_UNAVAILABLE") {
            return Err("Windows OCR の日本語言語パックが見つかりません。".to_string());
        }
        return Err(format!("OCR実行エラー: {}", stderr.trim()));
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut results = Vec::new();
    for line in stdout.lines() {
        if let Some(text) = line.strip_prefix("ROW:") {
            results.push(text.trim().to_string());
        }
    }
    while results.len() < rows.len() {
        results.push(String::new());
    }
    results.truncate(rows.len());
    Ok(results)
}

/// Normalize Japanese/ASCII text for robust OCR fuzzy matching.
/// - removes whitespace
/// - converts fullwidth ASCII to halfwidth & lowercases
/// - converts halfwidth katakana (with dakuten/handakuten combining) to fullwidth
/// - converts hiragana to katakana
/// - folds small kana (ッ→ツ, ャ→ヤ, ...) and strips dakuten/handakuten differences
pub fn normalize_for_match(input: &str) -> String {
    let mut chars: Vec<char> = Vec::new();
    let raw: Vec<char> = input.chars().collect();
    let mut i = 0;
    while i < raw.len() {
        let c = raw[i];
        if c.is_whitespace() || c == '　' {
            i += 1;
            continue;
        }
        // Fullwidth ASCII (！..～) -> halfwidth
        if ('\u{FF01}'..='\u{FF5E}').contains(&c) {
            let hw = char::from_u32(c as u32 - 0xFEE0).unwrap_or(c);
            chars.push(hw.to_ascii_lowercase());
            i += 1;
            continue;
        }
        // Halfwidth katakana -> fullwidth base (skip combining marks)
        if let Some(fw) = halfwidth_kana_to_full(c) {
            chars.push(fw);
            // Skip trailing halfwidth dakuten/handakuten since we fold voicing anyway
            if i + 1 < raw.len() && (raw[i + 1] == 'ﾞ' || raw[i + 1] == 'ﾟ') {
                i += 2;
            } else {
                i += 1;
            }
            continue;
        }
        if c == 'ﾞ' || c == 'ﾟ' || c == '\u{3099}' || c == '\u{309A}' {
            i += 1;
            continue;
        }
        // Hiragana -> Katakana
        let k = if ('\u{3041}'..='\u{3096}').contains(&c) {
            char::from_u32(c as u32 + 0x60).unwrap_or(c)
        } else {
            c
        };
        let folded = fold_kana_variant(k);
        chars.push(folded.to_ascii_lowercase());
        i += 1;
    }
    chars.into_iter().collect()
}

fn halfwidth_kana_to_full(c: char) -> Option<char> {
    let table: &[(char, char)] = &[
        ('ｦ', 'ヲ'), ('ｧ', 'ァ'), ('ｨ', 'ィ'), ('ｩ', 'ゥ'), ('ｪ', 'ェ'), ('ｫ', 'ォ'),
        ('ｬ', 'ャ'), ('ｭ', 'ュ'), ('ｮ', 'ョ'), ('ｯ', 'ッ'), ('ｰ', 'ー'),
        ('ｱ', 'ア'), ('ｲ', 'イ'), ('ｳ', 'ウ'), ('ｴ', 'エ'), ('ｵ', 'オ'),
        ('ｶ', 'カ'), ('ｷ', 'キ'), ('ｸ', 'ク'), ('ｹ', 'ケ'), ('ｺ', 'コ'),
        ('ｻ', 'サ'), ('ｼ', 'シ'), ('ｽ', 'ス'), ('ｾ', 'セ'), ('ｿ', 'ソ'),
        ('ﾀ', 'タ'), ('ﾁ', 'チ'), ('ﾂ', 'ツ'), ('ﾃ', 'テ'), ('ﾄ', 'ト'),
        ('ﾅ', 'ナ'), ('ﾆ', 'ニ'), ('ﾇ', 'ヌ'), ('ﾈ', 'ネ'), ('ﾉ', 'ノ'),
        ('ﾊ', 'ハ'), ('ﾋ', 'ヒ'), ('ﾌ', 'フ'), ('ﾍ', 'ヘ'), ('ﾎ', 'ホ'),
        ('ﾏ', 'マ'), ('ﾐ', 'ミ'), ('ﾑ', 'ム'), ('ﾒ', 'メ'), ('ﾓ', 'モ'),
        ('ﾔ', 'ヤ'), ('ﾕ', 'ユ'), ('ﾖ', 'ヨ'),
        ('ﾗ', 'ラ'), ('ﾘ', 'リ'), ('ﾙ', 'ル'), ('ﾚ', 'レ'), ('ﾛ', 'ロ'),
        ('ﾜ', 'ワ'), ('ﾝ', 'ン'),
    ];
    table.iter().find(|&&(h, _)| h == c).map(|&(_, f)| f)
}

fn fold_kana_variant(c: char) -> char {
    match c {
        // Small kana -> normal
        'ァ' => 'ア', 'ィ' => 'イ', 'ゥ' => 'ウ', 'ェ' => 'エ', 'ォ' => 'オ',
        'ッ' => 'ツ', 'ャ' => 'ヤ', 'ュ' => 'ユ', 'ョ' => 'ヨ', 'ヮ' => 'ワ',
        'ヵ' => 'カ', 'ヶ' => 'ケ',
        // Voiced / semi-voiced -> base
        'ガ' => 'カ', 'ギ' => 'キ', 'グ' => 'ク', 'ゲ' => 'ケ', 'ゴ' => 'コ',
        'ザ' => 'サ', 'ジ' => 'シ', 'ズ' => 'ス', 'ゼ' => 'セ', 'ゾ' => 'ソ',
        'ダ' => 'タ', 'ヂ' => 'チ', 'ヅ' => 'ツ', 'デ' => 'テ', 'ド' => 'ト',
        'バ' | 'パ' => 'ハ',
        'ビ' | 'ピ' => 'ヒ',
        'ブ' | 'プ' => 'フ',
        'ベ' | 'ペ' => 'ヘ',
        'ボ' | 'ポ' => 'ホ',
        'ヴ' => 'ウ',
        other => other,
    }
}

fn levenshtein(a: &[char], b: &[char]) -> usize {
    if a.is_empty() {
        return b.len();
    }
    if b.is_empty() {
        return a.len();
    }
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    let mut curr = vec![0usize; b.len() + 1];
    for (i, &ca) in a.iter().enumerate() {
        curr[0] = i + 1;
        for (j, &cb) in b.iter().enumerate() {
            let cost = if ca == cb { 0 } else { 1 };
            curr[j + 1] = (prev[j + 1] + 1)
                .min(curr[j] + 1)
                .min(prev[j] + cost);
        }
        std::mem::swap(&mut prev, &mut curr);
    }
    prev[b.len()]
}

/// Match `ocr_text` against one or more queries separated by `,`, `、`, or newline.
pub fn matches_friend_name(ocr_text: &str, query: &str) -> bool {
    let norm_ocr = normalize_for_match(ocr_text);
    if norm_ocr.is_empty() {
        return false;
    }
    let ocr_chars: Vec<char> = norm_ocr.chars().collect();

    for raw_part in query.split(|c| c == ',' || c == '、' || c == '\n' || c == '\r') {
        let part = raw_part.trim();
        if part.is_empty() {
            continue;
        }
        let norm_q = normalize_for_match(part);
        if norm_q.is_empty() {
            continue;
        }
        if norm_ocr.contains(&norm_q) || (norm_ocr.chars().count() >= 2 && norm_q.contains(&norm_ocr)) {
            return true;
        }
        let q_chars: Vec<char> = norm_q.chars().collect();
        let max_len = ocr_chars.len().max(q_chars.len());
        if max_len >= 3 {
            let dist = levenshtein(&ocr_chars, &q_chars);
            let sim = 1.0 - (dist as f64 / max_len as f64);
            if sim >= 0.72 {
                return true;
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::detector::{detect_screen, ScreenState};

    fn load_ppm(path: &Path) -> Frame {
        let data = fs::read(path).expect("failed to read ppm");
        let mut idx = 0usize;
        let mut tokens = Vec::new();
        while tokens.len() < 4 {
            while idx < data.len() && data[idx].is_ascii_whitespace() {
                idx += 1;
            }
            if data[idx] == b'#' {
                while idx < data.len() && data[idx] != b'\n' {
                    idx += 1;
                }
                continue;
            }
            let start = idx;
            while idx < data.len() && !data[idx].is_ascii_whitespace() {
                idx += 1;
            }
            tokens.push(std::str::from_utf8(&data[start..idx]).unwrap().to_string());
        }
        idx += 1;
        let w: usize = tokens[1].parse().unwrap();
        let h: usize = tokens[2].parse().unwrap();
        let rgb = &data[idx..idx + w * h * 3];
        let mut bgra = Vec::with_capacity(w * h * 4);
        for chunk in rgb.chunks_exact(3) {
            bgra.push(chunk[2]);
            bgra.push(chunk[1]);
            bgra.push(chunk[0]);
            bgra.push(255);
        }
        Frame { width: w, height: h, bgra }
    }

    #[test]
    fn ocr_name_matching() {
        // Simulated OCR outputs vs target names (small kana, missing kanji, dakuten loss)
        assert!(matches_friend_name("青眼の白龍おやっ", "青眼の白龍おやつ"));
        assert!(matches_friend_name("眼の白龍おやっ", "青眼の白龍おやつ"));
        assert!(matches_friend_name("真紅の凶星", "真紅眼の凶星"));
        assert!(matches_friend_name("テストちゃんのみみ", "テストちゃんのみみ"));
        assert!(matches_friend_name("魔法使いしゃないよ", "魔法使いじゃないよ"));
        assert!(matches_friend_name("星星星星星星", "星星星星星星"));
        assert!(matches_friend_name("たろう", "たろう"));
        // Multiple comma-separated targets
        assert!(matches_friend_name("たろう", "別の人、たろう, さらに別"));
        // Fullwidth / halfwidth / kana normalization
        assert!(matches_friend_name("ＡＢＣテスト", "abcてすと"));
        // Unrelated names must NOT match
        assert!(!matches_friend_name("たろう", "青眼の白龍おやつ"));
        assert!(!matches_friend_name("星星星星星星", "テストちゃんのみみ"));
        assert!(!matches_friend_name("", "たろう"));
    }

    #[test]
    fn real_windows_ocr_on_flist_ppm() {
        let Ok(dir_str) = std::env::var("MD_TEST_PPM_DIR") else {
            return;
        };
        let p = Path::new(&dir_str).join("flist_1024x576.ppm");
        if !p.exists() {
            return;
        }
        let frame = load_ppm(&p);
        let det = detect_screen(&frame);
        let rows = match det.state {
            ScreenState::FriendList { rows } => rows,
            other => panic!("expected FriendList, got {:?}", other),
        };
        assert_eq!(rows.len(), 7);
        let ranges: Vec<(f64, f64)> = rows.iter().map(|r| (r.y0, r.y1)).collect();
        let names = recognize_friend_names(&frame, &det.rect, &ranges).expect("OCR failed");
        assert_eq!(names.len(), 7);
        let non_empty = names.iter().filter(|n| !n.is_empty()).count();
        assert!(non_empty >= 5, "expected >= 5 OCR results, got {}", non_empty);
    }
}
