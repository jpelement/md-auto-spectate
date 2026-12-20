use crate::config::PlaybackMode;

/// Raw BGRA client image captured from Win32 `PrintWindow` (or converted for tests).
#[derive(Clone, Debug)]
pub struct Frame {
    pub width: usize,
    pub height: usize,
    pub bgra: Vec<u8>,
}

impl Frame {
    #[inline]
    pub fn pixel_rgb(&self, x: usize, y: usize) -> (u8, u8, u8) {
        let px = x.min(self.width.saturating_sub(1));
        let py = y.min(self.height.saturating_sub(1));
        let idx = (py * self.width + px) * 4;
        let b = self.bgra[idx];
        let g = self.bgra[idx + 1];
        let r = self.bgra[idx + 2];
        (r, g, b)
    }
}

/// Active 16:9 content rectangle inside the client area (handles letterbox/pillarbox).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ContentRect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl ContentRect {
    #[inline]
    pub fn to_client(&self, nx: f64, ny: f64) -> (i32, i32) {
        let cx = (self.x + nx * self.w).round() as i32;
        let cy = (self.y + ny * self.h).round() as i32;
        (cx, cy)
    }

    #[inline]
    fn sample_rgb(&self, frame: &Frame, nx: f64, ny: f64) -> (u8, u8, u8) {
        let max_x = frame.width.saturating_sub(1) as f64;
        let max_y = frame.height.saturating_sub(1) as f64;
        let px = (self.x + nx * self.w).round().clamp(0.0, max_x) as usize;
        let py = (self.y + ny * self.h).round().clamp(0.0, max_y) as usize;
        frame.pixel_rgb(px, py)
    }
}

/// Detect the inner 16:9 content rectangle, trimming black letterbox/pillarbox bars if present.
pub fn detect_content_rect(frame: &Frame) -> ContentRect {
    let fw = frame.width as f64;
    let fh = frame.height as f64;
    if fw < 10.0 || fh < 10.0 {
        return ContentRect {
            x: 0.0,
            y: 0.0,
            w: fw,
            h: fh,
        };
    }

    let target_aspect = 16.0 / 9.0;
    let cur_aspect = fw / fh;
    if (cur_aspect - target_aspect).abs() / target_aspect < 0.02 {
        return ContentRect {
            x: 0.0,
            y: 0.0,
            w: fw,
            h: fh,
        };
    }

    let row_is_pure_black = |y: usize| -> bool {
        let step = (frame.width / 48).max(1);
        let mut x = 0;
        while x < frame.width {
            let (r, g, b) = frame.pixel_rgb(x, y);
            if r > 2 || g > 2 || b > 2 {
                return false;
            }
            x += step;
        }
        true
    };

    let col_is_pure_black = |x: usize| -> bool {
        let step = (frame.height / 48).max(1);
        let mut y = 0;
        while y < frame.height {
            let (r, g, b) = frame.pixel_rgb(x, y);
            if r > 2 || g > 2 || b > 2 {
                return false;
            }
            y += step;
        }
        true
    };

    // Standard centered inscribed 16:9 inside full frame
    let centered = inscribe_16_9(0.0, 0.0, fw, fh);

    if cur_aspect < target_aspect {
        // Taller than 16:9 -> check top/bottom letterbox only
        let mut top = 0usize;
        while top < frame.height / 2 && row_is_pure_black(top) {
            top += 1;
        }
        let mut bottom = frame.height.saturating_sub(1);
        while bottom > top + 1 && row_is_pure_black(bottom) {
            bottom -= 1;
        }
        let bh = (bottom.saturating_sub(top) + 1) as f64;
        if bh < centered.h - 2.0 {
            return centered;
        }
        return inscribe_16_9(0.0, top as f64, fw, bh);
    } else {
        // Wider than 16:9 -> check left/right pillarbox only
        let mut left = 0usize;
        while left < frame.width / 2 && col_is_pure_black(left) {
            left += 1;
        }
        let mut right = frame.width.saturating_sub(1);
        while right > left + 1 && col_is_pure_black(right) {
            right -= 1;
        }
        let bw = (right.saturating_sub(left) + 1) as f64;
        if bw < centered.w - 2.0 {
            return centered;
        }
        return inscribe_16_9(left as f64, 0.0, bw, fh);
    }
}

fn inscribe_16_9(bx: f64, by: f64, bw: f64, bh: f64) -> ContentRect {
    let target = 16.0 / 9.0;
    let aspect = bw / bh;
    if aspect > target {
        let new_w = bh * target;
        ContentRect {
            x: bx + (bw - new_w) * 0.5,
            y: by,
            w: new_w,
            h: bh,
        }
    } else {
        let new_h = bw / target;
        ContentRect {
            x: bx,
            y: by + (bh - new_h) * 0.5,
            w: bw,
            h: new_h,
        }
    }
}

// 24x14 binary template extracted from uploaded Room screenshot "観戦" button
const TPL_KANSEN_W: usize = 24;
const TPL_KANSEN_H: usize = 14;
const TPL_KANSEN: [u32; TPL_KANSEN_H] = [
    0x080004, // ..#................#....
    0x1AA784, // ..#....####..#.#.#.##...
    0x2B268A, // .#.#...#.##..#..##.#.#..
    0x7BE7BE, // .#####.####..#####.####.
    0x7EA4BE, // .#####.#..#..#.#.######.
    0x1BE794, // ..#.#..####..#####.##...
    0x3BE7BE, // .#####.####..#####.###..
    0x39E79E, // .####..####..####..###..
    0x1883BE, // .#####.###.....#...##...
    0x188296, // .##.#..#.#.....#...##...
    0x5BE2BE, // .#####.#.#...#####.##.#.
    0x7E8296, // .##.#..#.#.....#.######.
    0x208646, // .##...#..##....#.....#..
    0x000000, // ........................
];

// 14x14 binary templates extracted from Duel bottom-right log button
const TPL_LOG_W: usize = 14;
const TPL_LOG_H: usize = 14;
const TPL_LOG_CLOSED: [u32; TPL_LOG_H] = [
    0x0020C2, // .#....##.....#
    0x0003F8, // ...#######....
    0x000FFC, // ..##########..
    0x001FFC, // ..###########.
    0x001BFC, // ..########.##.
    0x001FEC, // ..##.########.
    0x001804, // ..#........##.
    0x000BFC, // ..########.#..
    0x00180C, // ..##.......##.
    0x00080C, // ..##.......#..
    0x000804, // ..#........#..
    0x000804, // ..#........#..
    0x000C0C, // ..##......##..
    0x000008, // ...#..........
];
const TPL_LOG_OPEN: [u32; TPL_LOG_H] = [
    0x00200A, // .#.#.........#
    0x000038, // ...###........
    0x000078, // ...####.......
    0x0000E0, // .....###......
    0x0003C8, // ...#..####....
    0x000798, // ...##..####...
    0x000E78, // ...####..###..
    0x000F78, // ...####.####..
    0x0007D8, // ...##.#####...
    0x0003E0, // .....#####....
    0x0001F0, // ....#####.....
    0x0000F8, // ...#####......
    0x000078, // ...####.......
    0x000008, // ...#..........
];

// 12x14 binary template extracted from Duel Finished user-data (profile card) button
const TPL_USER_DATA_W: usize = 12;
const TPL_USER_DATA_H: usize = 14;
const TPL_USER_DATA: [u32; TPL_USER_DATA_H] = [
    0x03FC, // ..########..
    0x0602, // .#.......##.
    0x0402, // .#........#.
    0x0602, // .#.......##.
    0x040A, // .#.#......#.
    0x07CA, // .#.#..#####.
    0x07FA, // .#.########.
    0x07FE, // .##########.
    0x0402, // .#........#.
    0x07FE, // .##########.
    0x0402, // .#........#.
    0x07FE, // .##########.
    0x07FE, // .##########.
    0x0000, // ............
];

#[inline]
fn is_yellow(r: u8, g: u8, b: u8) -> bool {
    r > 130 && g > 140 && b < 115
}

#[inline]
fn is_lime(r: u8, g: u8, b: u8) -> bool {
    r > 150 && g > 160 && b < 90
}

#[inline]
fn is_glow_lime(r: u8, g: u8, b: u8) -> bool {
    g > 130 && (g as i32 - b as i32) > 35 && r > 70
}

#[inline]
fn is_bright_white(r: u8, g: u8, b: u8) -> bool {
    r > 175 && g > 175 && b > 175
}

#[inline]
fn is_red(r: u8, g: u8, b: u8) -> bool {
    r > 130 && g < 70 && b < 70
}

#[inline]
fn is_cyan(r: u8, g: u8, b: u8) -> bool {
    b > 90 && (b as i32 - r as i32) > 35 && g > 50
}

#[inline]
fn is_cyan_icon(r: u8, _g: u8, b: u8) -> bool {
    b > 90 && (b as i32 - r as i32) > 35
}

#[inline]
fn is_blue_line(r: u8, g: u8, b: u8) -> bool {
    b > 110 && r < 55 && g > 65
}

#[inline]
fn is_dark(r: u8, g: u8, b: u8) -> bool {
    (r as u16 + g as u16 + b as u16) < 3 * 55
}

#[inline]
fn is_very_dark(r: u8, g: u8, b: u8) -> bool {
    (r as u16 + g as u16 + b as u16) < 3 * 40
}

#[inline]
fn is_white(r: u8, g: u8, b: u8) -> bool {
    r > 185 && g > 185 && b > 185
}

#[inline]
fn is_dark_navy_drawer(r: u8, g: u8, b: u8) -> bool {
    (b as i32 - r as i32) >= 6 && r < 45 && b < 75 && g < 60
}

#[inline]
fn is_green_bar(r: u8, g: u8, b: u8) -> bool {
    g > 140 && b < 95 && r > 90
}

#[inline]
fn is_gold_sword(r: u8, g: u8, b: u8) -> bool {
    r > 150 && g > 120 && b < 80
}

#[inline]
fn is_blue_panel(r: u8, _g: u8, b: u8) -> bool {
    (b as i32 - r as i32) >= 12 && b > 30 && r < 45
}

#[inline]
fn is_pure_black(r: u8, g: u8, b: u8) -> bool {
    r < 15 && g < 15 && b < 15
}

#[inline]
fn is_game_settings_red(r: u8, g: u8, b: u8) -> bool {
    r > 110 && g < 40 && b < 40
}

#[inline]
fn is_game_settings_lime(r: u8, g: u8, b: u8) -> bool {
    r > 120 && g > 150 && b < 65
}

#[inline]
fn is_confirm_bang_pink(r: u8, g: u8, b: u8) -> bool {
    r > 190 && g < 75 && b > 40 && b < 130
}

#[inline]
fn is_dark_btn_inner(r: u8, g: u8, b: u8) -> bool {
    r < 24 && g < 24 && b < 24
}

fn region_ratio<F>(frame: &Frame, rect: &ContentRect, x0: f64, y0: f64, x1: f64, y1: f64, pred: F) -> f64
where
    F: Fn(u8, u8, u8) -> bool,
{
    let gw = (((x1 - x0) * rect.w).round() as usize).clamp(8, 64);
    let gh = (((y1 - y0) * rect.h).round() as usize).clamp(6, 48);
    let mut hits = 0usize;
    let total = gw * gh;
    for gy in 0..gh {
        let ny = y0 + (y1 - y0) * (gy as f64 + 0.5) / gh as f64;
        for gx in 0..gw {
            let nx = x0 + (x1 - x0) * (gx as f64 + 0.5) / gw as f64;
            let (r, g, b) = rect.sample_rgb(frame, nx, ny);
            if pred(r, g, b) {
                hits += 1;
            }
        }
    }
    if total == 0 { 0.0 } else { hits as f64 / total as f64 }
}

fn region_mean_luma(frame: &Frame, rect: &ContentRect, x0: f64, y0: f64, x1: f64, y1: f64) -> f64 {
    let gw = 16usize;
    let gh = 16usize;
    let n = (gw * gh) as f64;
    let mut sum = 0.0;
    for gy in 0..gh {
        let ny = y0 + (y1 - y0) * (gy as f64 + 0.5) / gh as f64;
        for gx in 0..gw {
            let nx = x0 + (x1 - x0) * (gx as f64 + 0.5) / gw as f64;
            let (r, g, b) = rect.sample_rgb(frame, nx, ny);
            sum += (r as f64 + g as f64 + b as f64) / 3.0;
        }
    }
    sum / n
}

fn region_bright_ratio(
    frame: &Frame,
    rect: &ContentRect,
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
    min_luma: f64,
) -> f64 {
    let gw = 20usize;
    let gh = 20usize;
    let mut hits = 0usize;
    for gy in 0..gh {
        let ny = y0 + (y1 - y0) * (gy as f64 + 0.5) / gh as f64;
        for gx in 0..gw {
            let nx = x0 + (x1 - x0) * (gx as f64 + 0.5) / gw as f64;
            let (r, g, b) = rect.sample_rgb(frame, nx, ny);
            if (r as f64 + g as f64 + b as f64) / 3.0 > min_luma {
                hits += 1;
            }
        }
    }
    hits as f64 / (gw * gh) as f64
}

fn yellow_text_x_span(
    frame: &Frame,
    rect: &ContentRect,
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
) -> Option<f64> {
    let gw = 96usize;
    let gh = 24usize;
    let mut min_gx: Option<usize> = None;
    let mut max_gx: Option<usize> = None;
    for gy in 0..gh {
        let ny = y0 + (y1 - y0) * (gy as f64 + 0.5) / gh as f64;
        for gx in 0..gw {
            let nx = x0 + (x1 - x0) * (gx as f64 + 0.5) / gw as f64;
            let (r, g, b) = rect.sample_rgb(frame, nx, ny);
            if is_yellow(r, g, b) {
                min_gx = Some(min_gx.map_or(gx, |m| m.min(gx)));
                max_gx = Some(max_gx.map_or(gx, |m| m.max(gx)));
            }
        }
    }
    match (min_gx, max_gx) {
        (Some(a), Some(b)) => Some((b - a) as f64 / gw as f64 * (x1 - x0)),
        _ => None,
    }
}

fn white_text_x_span(
    frame: &Frame,
    rect: &ContentRect,
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
) -> Option<f64> {
    let gw = 96usize;
    let gh = 24usize;
    let mut min_gx: Option<usize> = None;
    let mut max_gx: Option<usize> = None;
    for gy in 0..gh {
        let ny = y0 + (y1 - y0) * (gy as f64 + 0.5) / gh as f64;
        for gx in 0..gw {
            let nx = x0 + (x1 - x0) * (gx as f64 + 0.5) / gw as f64;
            let (r, g, b) = rect.sample_rgb(frame, nx, ny);
            if r > 170 && g > 170 && b > 170 {
                min_gx = Some(min_gx.map_or(gx, |m| m.min(gx)));
                max_gx = Some(max_gx.map_or(gx, |m| m.max(gx)));
            }
        }
    }
    match (min_gx, max_gx) {
        (Some(a), Some(b)) => Some((b - a) as f64 / gw as f64 * (x1 - x0)),
        _ => None,
    }
}

fn region_luma_std(frame: &Frame, rect: &ContentRect, x0: f64, y0: f64, x1: f64, y1: f64) -> f64 {
    let gw = 20usize;
    let gh = 20usize;
    let n = (gw * gh) as f64;
    let mut sum = 0.0;
    let mut sum_sq = 0.0;
    for gy in 0..gh {
        let ny = y0 + (y1 - y0) * (gy as f64 + 0.5) / gh as f64;
        for gx in 0..gw {
            let nx = x0 + (x1 - x0) * (gx as f64 + 0.5) / gw as f64;
            let (r, g, b) = rect.sample_rgb(frame, nx, ny);
            let l = (r as f64 + g as f64 + b as f64) / 3.0;
            sum += l;
            sum_sq += l * l;
        }
    }
    let mean = sum / n;
    let var = (sum_sq / n - mean * mean).max(0.0);
    var.sqrt()
}

fn compute_template_ncc<F>(
    frame: &Frame,
    rect: &ContentRect,
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
    tpl: &[u32],
    tw: usize,
    th: usize,
    pred: F,
) -> f64
where
    F: Fn(u8, u8, u8) -> bool,
{
    let n = (tw * th) as f64;
    let mut sum_a = 0.0;
    let mut sum_b = 0.0;
    let mut sum_aa = 0.0;
    let mut sum_bb = 0.0;
    let mut sum_ab = 0.0;

    for gy in 0..th {
        let ny = y0 + (y1 - y0) * (gy as f64 + 0.5) / th as f64;
        let row = tpl[gy];
        for gx in 0..tw {
            let nx = x0 + (x1 - x0) * (gx as f64 + 0.5) / tw as f64;
            let (r, g, b) = rect.sample_rgb(frame, nx, ny);
            let a = if (row & (1u32 << gx)) != 0 { 1.0 } else { 0.0 };
            let c = if pred(r, g, b) { 1.0 } else { 0.0 };
            sum_a += a;
            sum_b += c;
            sum_aa += a * a;
            sum_bb += c * c;
            sum_ab += a * c;
        }
    }

    let cov = sum_ab - (sum_a * sum_b) / n;
    let var_a = (sum_aa - (sum_a * sum_a) / n).max(0.0);
    let var_b = (sum_bb - (sum_b * sum_b) / n).max(0.0);
    let denom = (var_a * var_b).sqrt();
    if denom < 1e-6 {
        0.0
    } else {
        cov / denom
    }
}

fn max_shifted_ncc<F>(
    frame: &Frame,
    rect: &ContentRect,
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
    tpl: &[u32],
    tw: usize,
    th: usize,
    shift: f64,
    pred: &F,
) -> f64
where
    F: Fn(u8, u8, u8) -> bool,
{
    let mut best = -1.0f64;
    for dy in [-shift, 0.0, shift] {
        for dx in [-shift, 0.0, shift] {
            let s = compute_template_ncc(
                frame,
                rect,
                x0 + dx,
                y0 + dy,
                x1 + dx,
                y1 + dy,
                tpl,
                tw,
                th,
                pred,
            );
            if s > best {
                best = s;
            }
        }
    }
    best
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogButtonState {
    Closed,
    Open,
    Unknown,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TableStatus {
    pub index: u8, // 1..=4
    pub can_spectate: bool,
    pub click_nx: f64,
    pub click_ny: f64,
    pub left_icon_std: f64,
    pub right_icon_std: f64,
    pub left_icon_bright: f64,
    pub right_icon_bright: f64,
    pub text_x_span: f64,
    pub center_yellow: f64,
    pub flank_l_yellow: f64,
    pub flank_r_yellow: f64,
    pub ncc_kansen: f64,
}

/// Compact visual fingerprint of a friend row (icon RGB + name luma) so we can recognize
/// the same player even if the friend list reorders, and distinguish different players sharing an icon.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FriendSignature {
    pub icon_rgb: [u8; 12 * 12 * 3],
    pub name_luma: [u8; 24 * 8],
}

impl FriendSignature {
    pub fn from_row(frame: &Frame, rect: &ContentRect, y0: f64, y1: f64) -> Self {
        let cy = (y0 + y1) * 0.5;
        let fy0 = (cy - 0.028).max(0.0);
        let fy1 = (cy + 0.028).min(1.0);

        let mut icon_rgb = [0u8; 12 * 12 * 3];
        for gy in 0..12 {
            let ny0 = fy0 + (fy1 - fy0) * gy as f64 / 12.0;
            let ny1 = fy0 + (fy1 - fy0) * (gy + 1) as f64 / 12.0;
            let py0 = (rect.y + ny0 * rect.h)
                .round()
                .clamp(0.0, frame.height.saturating_sub(1) as f64) as usize;
            let py1 = ((rect.y + ny1 * rect.h).round() as usize)
                .max(py0 + 1)
                .min(frame.height);
            for gx in 0..12 {
                let nx0 = 0.597 + (0.630 - 0.597) * gx as f64 / 12.0;
                let nx1 = 0.597 + (0.630 - 0.597) * (gx + 1) as f64 / 12.0;
                let px0 = (rect.x + nx0 * rect.w)
                    .round()
                    .clamp(0.0, frame.width.saturating_sub(1) as f64) as usize;
                let px1 = ((rect.x + nx1 * rect.w).round() as usize)
                    .max(px0 + 1)
                    .min(frame.width);
                let (mut sr, mut sg, mut sb, mut cnt) = (0u64, 0u64, 0u64, 0u64);
                for py in py0..py1 {
                    for px in px0..px1 {
                        let (r, g, b) = frame.pixel_rgb(px, py);
                        sr += r as u64;
                        sg += g as u64;
                        sb += b as u64;
                        cnt += 1;
                    }
                }
                let i = (gy * 12 + gx) * 3;
                if cnt > 0 {
                    icon_rgb[i] = (sr / cnt) as u8;
                    icon_rgb[i + 1] = (sg / cnt) as u8;
                    icon_rgb[i + 2] = (sb / cnt) as u8;
                }
            }
        }

        let mut name_luma = [0u8; 24 * 8];
        for gy in 0..8 {
            let ny0 = fy0 + (fy1 - fy0) * gy as f64 / 8.0;
            let ny1 = fy0 + (fy1 - fy0) * (gy + 1) as f64 / 8.0;
            let py0 = (rect.y + ny0 * rect.h)
                .round()
                .clamp(0.0, frame.height.saturating_sub(1) as f64) as usize;
            let py1 = ((rect.y + ny1 * rect.h).round() as usize)
                .max(py0 + 1)
                .min(frame.height);
            for gx in 0..24 {
                let nx0 = 0.636 + (0.800 - 0.636) * gx as f64 / 24.0;
                let nx1 = 0.636 + (0.800 - 0.636) * (gx + 1) as f64 / 24.0;
                let px0 = (rect.x + nx0 * rect.w)
                    .round()
                    .clamp(0.0, frame.width.saturating_sub(1) as f64) as usize;
                let px1 = ((rect.x + nx1 * rect.w).round() as usize)
                    .max(px0 + 1)
                    .min(frame.width);
                let (mut sl, mut cnt) = (0u64, 0u64);
                for py in py0..py1 {
                    for px in px0..px1 {
                        let (r, g, b) = frame.pixel_rgb(px, py);
                        sl += (r as u64 + g as u64 + b as u64) / 3;
                        cnt += 1;
                    }
                }
                if cnt > 0 {
                    name_luma[gy * 24 + gx] = (sl / cnt) as u8;
                }
            }
        }

        Self {
            icon_rgb,
            name_luma,
        }
    }

    pub fn is_same_player(&self, other: &FriendSignature) -> bool {
        // Best icon RGB MAD across 1-cell vertical shift (-1, 0, +1)
        let mut best_icon_mad = f64::INFINITY;
        for dy in -1i32..=1 {
            let a0 = dy.max(0) as usize;
            let a1 = (12 + dy).min(12) as usize;
            let b0 = (-dy).max(0) as usize;
            let mut sum = 0.0f64;
            let mut cnt = 0usize;
            for r in 0..(a1 - a0) {
                let ra = (a0 + r) * 12 * 3;
                let rb = (b0 + r) * 12 * 3;
                for k in 0..(12 * 3) {
                    sum += (self.icon_rgb[ra + k] as f64 - other.icon_rgb[rb + k] as f64).abs();
                    cnt += 1;
                }
            }
            if cnt > 0 {
                best_icon_mad = best_icon_mad.min(sum / cnt as f64);
            }
        }
        if best_icon_mad >= 22.0 {
            return false;
        }

        // Best name luma NCC across 1-cell vertical shift (-1, 0, +1)
        let mut best_ncc = -1.0f64;
        let mut had_variance = false;
        for dy in -1i32..=1 {
            let a0 = dy.max(0) as usize;
            let a1 = (8 + dy).min(8) as usize;
            let b0 = (-dy).max(0) as usize;
            let rows = a1 - a0;
            let n = (rows * 24) as f64;
            let (mut sa, mut sb, mut saa, mut sbb, mut sab) = (0.0, 0.0, 0.0, 0.0, 0.0);
            for r in 0..rows {
                let ra = (a0 + r) * 24;
                let rb = (b0 + r) * 24;
                for k in 0..24 {
                    let a = self.name_luma[ra + k] as f64;
                    let b = other.name_luma[rb + k] as f64;
                    sa += a;
                    sb += b;
                    saa += a * a;
                    sbb += b * b;
                    sab += a * b;
                }
            }
            let cov = sab - (sa * sb) / n;
            let var_a = (saa - (sa * sa) / n).max(0.0);
            let var_b = (sbb - (sb * sb) / n).max(0.0);
            let denom = (var_a * var_b).sqrt();
            if denom >= 1e-3 {
                had_variance = true;
                best_ncc = best_ncc.max(cov / denom);
            }
        }
        if !had_variance {
            return best_icon_mad < 12.0;
        }
        best_ncc >= 0.80
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct FriendRow {
    pub index: u8, // 1-based visible row index
    pub y0: f64,
    pub y1: f64,
    pub click_nx: f64,
    pub click_ny: f64,
    pub in_duel: bool,
    pub gold_sword: f64,
    pub signature: FriendSignature,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DuelBoardSnapshot {
    pub board_rgb: Vec<[u8; 3]>,
    pub lp_luma: Vec<u8>,
    pub log_luma: Option<Vec<u8>>,
}

impl DuelBoardSnapshot {
    fn sample_box_rgb(
        frame: &Frame,
        rect: &ContentRect,
        x0: f64,
        y0: f64,
        x1: f64,
        y1: f64,
        sub: usize,
    ) -> [u8; 3] {
        let mut sr = 0u32;
        let mut sg = 0u32;
        let mut sb = 0u32;
        let total = (sub * sub) as u32;
        for sy in 0..sub {
            let ny = y0 + (y1 - y0) * (sy as f64 + 0.5) / sub as f64;
            for sx in 0..sub {
                let nx = x0 + (x1 - x0) * (sx as f64 + 0.5) / sub as f64;
                let (r, g, b) = rect.sample_rgb(frame, nx, ny);
                sr += r as u32;
                sg += g as u32;
                sb += b as u32;
            }
        }
        [
            (sr / total) as u8,
            (sg / total) as u8,
            (sb / total) as u8,
        ]
    }

    fn capture_rgb_grid(
        frame: &Frame,
        rect: &ContentRect,
        x0: f64,
        y0: f64,
        x1: f64,
        y1: f64,
        cols: usize,
        rows: usize,
        sub: usize,
    ) -> Vec<[u8; 3]> {
        let mut out = Vec::with_capacity(cols * rows);
        let cw = (x1 - x0) / cols as f64;
        let ch = (y1 - y0) / rows as f64;
        for gy in 0..rows {
            let cy0 = y0 + ch * gy as f64;
            let cy1 = cy0 + ch;
            for gx in 0..cols {
                let cx0 = x0 + cw * gx as f64;
                let cx1 = cx0 + cw;
                out.push(Self::sample_box_rgb(frame, rect, cx0, cy0, cx1, cy1, sub));
            }
        }
        out
    }

    fn capture_luma_grid(
        frame: &Frame,
        rect: &ContentRect,
        x0: f64,
        y0: f64,
        x1: f64,
        y1: f64,
        cols: usize,
        rows: usize,
        sub: usize,
    ) -> Vec<u8> {
        let mut out = Vec::with_capacity(cols * rows);
        let cw = (x1 - x0) / cols as f64;
        let ch = (y1 - y0) / rows as f64;
        for gy in 0..rows {
            let cy0 = y0 + ch * gy as f64;
            let cy1 = cy0 + ch;
            for gx in 0..cols {
                let cx0 = x0 + cw * gx as f64;
                let cx1 = cx0 + cw;
                let rgb = Self::sample_box_rgb(frame, rect, cx0, cy0, cx1, cy1, sub);
                out.push(((rgb[0] as u16 + rgb[1] as u16 + rgb[2] as u16) / 3) as u8);
            }
        }
        out
    }

    pub fn capture(frame: &Frame, rect: &ContentRect, include_log: bool) -> Self {
        // Excludes left/right mate zones and top-left spectator counter.
        let board_rgb = Self::capture_rgb_grid(frame, rect, 0.20, 0.03, 0.80, 0.88, 16, 10, 4);
        let mut lp_luma = Self::capture_luma_grid(frame, rect, 0.82, 0.05, 0.93, 0.10, 8, 4, 3);
        let lp_bottom = Self::capture_luma_grid(frame, rect, 0.11, 0.93, 0.22, 0.98, 8, 4, 3);
        lp_luma.extend_from_slice(&lp_bottom);
        let log_luma = if include_log {
            Some(Self::capture_luma_grid(
                frame, rect, 0.825, 0.16, 0.980, 0.86, 6, 12, 3,
            ))
        } else {
            None
        };
        Self {
            board_rgb,
            lp_luma,
            log_luma,
        }
    }

    pub fn has_significant_change(&self, other: &Self) -> bool {
        if self.board_rgb.len() != other.board_rgb.len()
            || self.lp_luma.len() != other.lp_luma.len()
        {
            return true;
        }
        let mut board_max_diff = 0.0f64;
        let mut board_sum_diff = 0.0f64;
        for (a, b) in self.board_rgb.iter().zip(other.board_rgb.iter()) {
            let d = (a[0].abs_diff(b[0]) as f64
                + a[1].abs_diff(b[1]) as f64
                + a[2].abs_diff(b[2]) as f64)
                / 3.0;
            if d > board_max_diff {
                board_max_diff = d;
            }
            board_sum_diff += d;
        }
        let board_mean_diff = if self.board_rgb.is_empty() {
            0.0
        } else {
            board_sum_diff / self.board_rgb.len() as f64
        };

        let mut lp_max_diff = 0.0f64;
        for (a, b) in self.lp_luma.iter().zip(other.lp_luma.iter()) {
            let d = a.abs_diff(*b) as f64;
            if d > lp_max_diff {
                lp_max_diff = d;
            }
        }

        let mut log_max_diff = 0.0f64;
        if let (Some(la), Some(lb)) = (&self.log_luma, &other.log_luma) {
            if la.len() == lb.len() {
                for (a, b) in la.iter().zip(lb.iter()) {
                    let d = a.abs_diff(*b) as f64;
                    if d > log_max_diff {
                        log_max_diff = d;
                    }
                }
            } else {
                log_max_diff = 255.0;
            }
        }

        board_max_diff >= 18.0
            || board_mean_diff >= 4.5
            || lp_max_diff >= 18.0
            || log_max_diff >= 14.0
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum ScreenState {
    SpectateDialog,
    FriendModal {
        can_spectate: bool,
    },
    NoticeOkDialog,
    GameSettings,
    EndSpectateConfirm,
    ServerErrorRetry,
    Finished,
    InDuel {
        log_state: LogButtonState,
        ncc_closed: f64,
        ncc_open: f64,
        speed_active: bool,
    },
    Room {
        tables: Vec<TableStatus>,
    },
    FriendList {
        rows: Vec<FriendRow>,
    },
    Home {
        friend_dueling: bool,
    },
    Unknown,
}

impl ScreenState {
    pub fn short_label(&self) -> &'static str {
        match self {
            ScreenState::SpectateDialog => "観戦開始ダイアログ",
            ScreenState::FriendModal { can_spectate } => {
                if *can_spectate {
                    "フレンドメニュー（観戦可）"
                } else {
                    "フレンドメニュー（観戦不可）"
                }
            }
            ScreenState::NoticeOkDialog => "通知ダイアログ（OK）",
            ScreenState::GameSettings => "ゲーム設定画面",
            ScreenState::EndSpectateConfirm => "観戦終了確認ダイアログ",
            ScreenState::ServerErrorRetry => "サーバーエラー（リトライ）",
            ScreenState::Finished => "デュエル終了画面",
            ScreenState::InDuel {
                log_state,
                speed_active,
                ..
            } => match (log_state, speed_active) {
                (LogButtonState::Closed, false) => "デュエル観戦中（ログ閉・通常）",
                (LogButtonState::Closed, true) => "デュエル観戦中（ログ閉・倍速）",
                (LogButtonState::Open, false) => "デュエル観戦中（ログ開・通常）",
                (LogButtonState::Open, true) => "デュエル観戦中（ログ開・倍速）",
                (LogButtonState::Unknown, false) => "デュエル観戦中（判定中・通常）",
                (LogButtonState::Unknown, true) => "デュエル観戦中（判定中・倍速）",
            },
            ScreenState::Room { .. } => "ルームマッチ画面",
            ScreenState::FriendList { .. } => "フレンド一覧画面",
            ScreenState::Home { .. } => "ホーム画面",
            ScreenState::Unknown => "その他 / ロード中",
        }
    }

    pub fn kind_id(&self) -> u8 {
        match self {
            ScreenState::SpectateDialog => 1,
            ScreenState::Finished => 2,
            ScreenState::InDuel { .. } => 3,
            ScreenState::Room { .. } => 4,
            ScreenState::FriendModal { .. } => 5,
            ScreenState::FriendList { .. } => 6,
            ScreenState::Home { .. } => 7,
            ScreenState::NoticeOkDialog => 8,
            ScreenState::GameSettings => 9,
            ScreenState::EndSpectateConfirm => 10,
            ScreenState::ServerErrorRetry => 11,
            ScreenState::Unknown => 0,
        }
    }

    pub fn spectate_dialog_click(mode: PlaybackMode) -> (f64, f64) {
        match mode {
            PlaybackMode::FromStart => (0.500, 0.442),
            PlaybackMode::FromCurrent => (0.500, 0.523),
        }
    }

    pub fn finished_ok_click() -> (f64, f64) {
        (0.500, 0.897)
    }

    pub fn log_button_click() -> (f64, f64) {
        (0.968, 0.942)
    }

    pub fn speed_button_click() -> (f64, f64) {
        (0.808, 0.942)
    }

    pub fn home_friend_button_click() -> (f64, f64) {
        (0.888, 0.051)
    }

    pub fn friend_modal_spectate_click() -> (f64, f64) {
        (0.500, 0.685)
    }

    pub fn friend_modal_cancel_click() -> (f64, f64) {
        (0.500, 0.880)
    }

    pub fn friend_list_close_click() -> (f64, f64) {
        (0.300, 0.500)
    }

    pub fn notice_ok_click() -> (f64, f64) {
        (0.500, 0.543)
    }

    pub fn duel_settings_gear_click() -> (f64, f64) {
        (0.031, 0.056)
    }

    pub fn game_settings_end_spectate_click() -> (f64, f64) {
        (0.146, 0.896)
    }

    pub fn end_spectate_confirm_yes_click() -> (f64, f64) {
        (0.595, 0.600)
    }

    pub fn server_error_retry_click() -> (f64, f64) {
        (0.595, 0.600)
    }
}

#[derive(Clone, Debug)]
pub struct DetectionResult {
    pub rect: ContentRect,
    pub state: ScreenState,
}

pub fn detect_screen(frame: &Frame) -> DetectionResult {
    let rect = detect_content_rect(frame);

    // 1. SpectateDialog ("どこから再生しますか？") — focus-independent
    // Matches regardless of which of the 3 buttons (はじめから / 現在のところから / キャンセル) is focused.
    let dlg_blue = region_ratio(frame, &rect, 0.30, 0.370, 0.70, 0.388, is_blue_line);
    let side_l_luma = region_mean_luma(frame, &rect, 0.04, 0.20, 0.14, 0.80);
    let side_r_luma = region_mean_luma(frame, &rect, 0.86, 0.20, 0.96, 0.80);
    let dlg_btn1_dark = region_ratio(frame, &rect, 0.34, 0.420, 0.66, 0.465, is_very_dark);
    let dlg_btn2_dark = region_ratio(frame, &rect, 0.34, 0.500, 0.66, 0.545, is_very_dark);
    let dlg_btn3_dark = region_ratio(frame, &rect, 0.34, 0.618, 0.66, 0.654, is_very_dark);
    let dark_btns = (dlg_btn1_dark >= 0.60) as u8
        + (dlg_btn2_dark >= 0.60) as u8
        + (dlg_btn3_dark >= 0.60) as u8;
    let dlg_cancel_lime = region_ratio(frame, &rect, 0.315, 0.602, 0.340, 0.630, is_lime);
    let dlg_cancel_txt = region_ratio(frame, &rect, 0.460, 0.625, 0.540, 0.650, is_yellow);
    let dlg_cancel_border = region_bright_ratio(frame, &rect, 0.36, 0.602, 0.64, 0.618, 110.0);
    let dlg_cancel_present =
        dlg_cancel_lime >= 0.03 || dlg_cancel_txt >= 0.025 || dlg_cancel_border >= 0.05;
    if dlg_blue >= 0.08
        && side_l_luma < 48.0
        && side_r_luma < 48.0
        && dark_btns >= 2
        && dlg_cancel_present
    {
        return DetectionResult {
            rect,
            state: ScreenState::SpectateDialog,
        };
    }

    // 2. FriendModal (プロフィール / ピン止め / デュエル観戦 / フレンド対戦 / キャンセル)
    if dlg_blue < 0.05 && side_l_luma < 48.0 && side_r_luma < 48.0 {
        let fm_b1 = region_ratio(frame, &rect, 0.34, 0.500, 0.66, 0.545, is_very_dark);
        let fm_b2 = region_ratio(frame, &rect, 0.34, 0.580, 0.66, 0.625, is_very_dark);
        let fm_b3 = region_ratio(frame, &rect, 0.34, 0.660, 0.66, 0.705, is_very_dark);
        let fm_b4 = region_ratio(frame, &rect, 0.34, 0.740, 0.66, 0.785, is_very_dark);
        let fm_b5 = region_ratio(frame, &rect, 0.34, 0.860, 0.66, 0.898, is_very_dark);
        let fm_dark_cnt = (fm_b1 >= 0.70) as u8
            + (fm_b2 >= 0.70) as u8
            + (fm_b3 >= 0.70) as u8
            + (fm_b4 >= 0.70) as u8
            + (fm_b5 >= 0.70) as u8;
        let fm_cancel_lime = region_ratio(frame, &rect, 0.315, 0.850, 0.340, 0.878, is_lime);
        let fm_border = region_bright_ratio(frame, &rect, 0.38, 0.484, 0.62, 0.496, 110.0);
        if fm_dark_cnt >= 4 && (fm_cancel_lime >= 0.04 || fm_border >= 0.08) {
            let spec_white = region_ratio(frame, &rect, 0.43, 0.665, 0.57, 0.705, |r, g, b| {
                r > 170 && g > 170 && b > 170
            });
            let spec_yellow = region_ratio(frame, &rect, 0.43, 0.665, 0.57, 0.705, is_yellow);
            let can_spectate = spec_white >= 0.010 || spec_yellow >= 0.010;
            return DetectionResult {
                rect,
                state: ScreenState::FriendModal { can_spectate },
            };
        }

        // 2b. NoticeOkDialog (single centered "OK" button, e.g. "観戦できません")
        // Strictly separated from 2-button confirm dialogs ("テーブルを離れますがよろしいですか？")
        // by requiring blue panel flanks and zero 2-button lime corners.
        let panel_t = region_ratio(frame, &rect, 0.27, 0.388, 0.73, 0.425, is_blue_panel);
        let fl_blue = region_ratio(frame, &rect, 0.330, 0.522, 0.400, 0.566, is_blue_panel);
        let fr_blue = region_ratio(frame, &rect, 0.600, 0.522, 0.670, 0.566, is_blue_panel);
        let mid_blk = region_ratio(frame, &rect, 0.425, 0.522, 0.575, 0.566, is_pure_black);
        let lime_l2 = region_ratio(frame, &rect, 0.315, 0.514, 0.340, 0.542, is_lime);
        let lime_r2 = region_ratio(frame, &rect, 0.505, 0.514, 0.530, 0.542, is_lime);
        let lime_c1 = region_ratio(frame, &rect, 0.410, 0.514, 0.432, 0.542, is_lime);
        let ok_txt = region_ratio(frame, &rect, 0.484, 0.531, 0.516, 0.558, |r, g, b| {
            is_yellow(r, g, b) || is_white(r, g, b)
        });
        let mid_bot_glow = region_ratio(frame, &rect, 0.425, 0.562, 0.575, 0.574, is_glow_lime);
        if panel_t >= 0.55
            && fl_blue >= 0.70
            && fr_blue >= 0.70
            && lime_l2 < 0.03
            && lime_r2 < 0.03
            && ((mid_blk >= 0.70 && (lime_c1 >= 0.06 || ok_txt >= 0.03))
                || (mid_bot_glow >= 0.08 && ok_txt >= 0.03))
        {
            return DetectionResult {
                rect,
                state: ScreenState::NoticeOkDialog,
            };
        }
    }

    // 2c. EndSpectateConfirm ("! 観戦終了 / キャンセル | はい") vs ServerErrorRetry ("! エラー / 再起動 | リトライ")
    // Strictly separated from leave-table 2-button dialog by pink `!` icon, blue divider, and lower dark buttons.
    if side_l_luma < 48.0 && side_r_luma < 48.0 {
        let ec_bng = region_ratio(frame, &rect, 0.450, 0.365, 0.492, 0.415, is_confirm_bang_pink);
        let ec_bl = region_ratio(frame, &rect, 0.280, 0.445, 0.720, 0.462, is_blue_line);
        let ec_lbt = region_ratio(frame, &rect, 0.330, 0.580, 0.480, 0.625, is_dark_btn_inner);
        let ec_rbt = region_ratio(frame, &rect, 0.520, 0.580, 0.670, 0.625, is_dark_btn_inner);
        let ec_lbt_glow = region_ratio(frame, &rect, 0.330, 0.620, 0.480, 0.634, is_glow_lime);
        let ec_rbt_glow = region_ratio(frame, &rect, 0.520, 0.620, 0.670, 0.634, is_glow_lime);
        if ec_bng >= 0.12
            && ec_bl >= 0.08
            && (ec_lbt >= 0.70 || ec_lbt_glow >= 0.08)
            && (ec_rbt >= 0.70 || ec_rbt_glow >= 0.08)
        {
            let left_span =
                yellow_text_x_span(frame, &rect, 0.340, 0.585, 0.470, 0.620).unwrap_or(0.0);
            let right_span =
                yellow_text_x_span(frame, &rect, 0.530, 0.585, 0.660, 0.620).unwrap_or(0.0);
            let hdr_span =
                white_text_x_span(frame, &rect, 0.488, 0.370, 0.570, 0.412).unwrap_or(0.0);
            let state = if right_span >= 0.030
                && left_span <= 0.044
                && right_span > left_span
                && hdr_span <= 0.045
            {
                ScreenState::ServerErrorRetry
            } else {
                ScreenState::EndSpectateConfirm
            };
            return DetectionResult { rect, state };
        }
    }

    // 3. Finished ("FINISHED" + symmetric user-data buttons + OK button, hover-immune)
    let gear_cyan = region_ratio(frame, &rect, 0.012, 0.025, 0.052, 0.090, is_cyan);
    if gear_cyan < 0.12 {
        let ud_ncc_l = max_shifted_ncc(
            frame,
            &rect,
            0.374,
            0.761,
            0.398,
            0.811,
            &TPL_USER_DATA,
            TPL_USER_DATA_W,
            TPL_USER_DATA_H,
            0.002,
            &is_bright_white,
        );
        let ud_ncc_r = max_shifted_ncc(
            frame,
            &rect,
            0.602,
            0.761,
            0.626,
            0.811,
            &TPL_USER_DATA,
            TPL_USER_DATA_W,
            TPL_USER_DATA_H,
            0.002,
            &is_bright_white,
        );
        let ud_dk_l = region_ratio(frame, &rect, 0.365, 0.752, 0.407, 0.819, is_very_dark);
        let ud_dk_r = region_ratio(frame, &rect, 0.593, 0.752, 0.635, 0.819, is_very_dark);
        let userdata_both = ud_ncc_l >= 0.48 && ud_ncc_r >= 0.48 && ud_dk_l >= 0.35 && ud_dk_r >= 0.35;

        let ok_dark = region_ratio(frame, &rect, 0.375, 0.873, 0.625, 0.922, is_very_dark);
        let ok_lime = region_ratio(frame, &rect, 0.364, 0.869, 0.386, 0.896, is_lime);
        let ok_txt = region_ratio(frame, &rect, 0.480, 0.882, 0.520, 0.914, is_yellow);
        let ok_unhovered = ok_dark >= 0.65 && ok_lime >= 0.06 && ok_txt >= 0.015;

        let ok_top_glow = region_ratio(frame, &rect, 0.375, 0.866, 0.625, 0.880, is_glow_lime);
        let ok_bot_glow = region_ratio(frame, &rect, 0.375, 0.916, 0.625, 0.930, is_glow_lime);
        let ok_hovered_glow = ok_top_glow >= 0.06 && ok_bot_glow >= 0.08 && ok_txt >= 0.025;

        if userdata_both || ok_unhovered || ok_hovered_glow {
            return DetectionResult {
                rect,
                state: ScreenState::Finished,
            };
        }
    }

    // 3. InDuel (top-left gear + bottom-right 'i' & log circular buttons)
    let info_cyan = region_ratio(frame, &rect, 0.847, 0.911, 0.883, 0.973, is_cyan);
    let info_dark = region_ratio(frame, &rect, 0.847, 0.911, 0.883, 0.973, is_dark);
    let log_cyan = region_ratio(frame, &rect, 0.950, 0.911, 0.986, 0.973, is_cyan);
    let log_dark = region_ratio(frame, &rect, 0.950, 0.911, 0.986, 0.973, is_dark);
    if gear_cyan >= 0.14
        && info_cyan >= 0.22
        && info_dark >= 0.18
        && log_cyan >= 0.14
        && log_dark >= 0.25
    {
        let ncc_closed = max_shifted_ncc(
            frame,
            &rect,
            0.955,
            0.918,
            0.981,
            0.966,
            &TPL_LOG_CLOSED,
            TPL_LOG_W,
            TPL_LOG_H,
            0.002,
            &is_cyan_icon,
        );
        let ncc_open = max_shifted_ncc(
            frame,
            &rect,
            0.955,
            0.918,
            0.981,
            0.966,
            &TPL_LOG_OPEN,
            TPL_LOG_W,
            TPL_LOG_H,
            0.002,
            &is_cyan_icon,
        );
        let log_state = if ncc_closed >= 0.45 && ncc_closed > ncc_open + 0.15 {
            LogButtonState::Closed
        } else if ncc_open >= 0.45 && ncc_open > ncc_closed + 0.15 {
            LogButtonState::Open
        } else {
            LogButtonState::Unknown
        };
        let speed_luma = region_mean_luma(frame, &rect, 0.793, 0.916, 0.823, 0.968);
        let speed_bright = region_bright_ratio(frame, &rect, 0.793, 0.916, 0.823, 0.968, 160.0);
        let speed_dark = region_ratio(frame, &rect, 0.793, 0.916, 0.823, 0.968, |r, g, b| {
            (r as u16 + g as u16 + b as u16) < 3 * 85
        });
        let speed_active = speed_luma >= 148.0 && speed_bright >= 0.50 && speed_dark <= 0.20;
        return DetectionResult {
            rect,
            state: ScreenState::InDuel {
                log_state,
                ncc_closed,
                ncc_open,
                speed_active,
            },
        };
    }

    // 3b. GameSettings ("ゲーム設定" overlay with bottom-left red "観戦終了" button)
    let gs_red = region_ratio(frame, &rect, 0.070, 0.880, 0.220, 0.935, is_game_settings_red);
    let gs_lim1 = region_ratio(frame, &rect, 0.070, 0.130, 0.220, 0.185, is_game_settings_lime);
    let gs_lim2 = region_ratio(frame, &rect, 0.070, 0.205, 0.220, 0.265, is_game_settings_lime);
    if gs_red >= 0.25 && (gs_lim1 >= 0.35 || gs_lim2 >= 0.35) {
        return DetectionResult {
            rect,
            state: ScreenState::GameSettings,
        };
    }

    // 4. Room (top-left yellow back arrow + right-menu red "退出する")
    let back_yellow = region_ratio(frame, &rect, 0.014, 0.035, 0.040, 0.085, is_yellow);
    let exit_red = region_ratio(frame, &rect, 0.645, 0.415, 0.715, 0.455, is_red);
    if back_yellow >= 0.03 && exit_red >= 0.012 {
        let headers = detect_table_headers(frame, &rect);
        let mut tables = Vec::new();
        for (i, &(_hy0, hy1)) in headers.iter().take(4).enumerate() {
            let idx = (i + 1) as u8;
            let icon_y0 = hy1 + 0.015;
            let icon_y1 = (hy1 + 0.115).min(0.995);
            let left_std = region_luma_std(frame, &rect, 0.175, icon_y0, 0.235, icon_y1);
            let right_std = region_luma_std(frame, &rect, 0.490, icon_y0, 0.550, icon_y1);
            let left_bright = region_bright_ratio(frame, &rect, 0.175, icon_y0, 0.235, icon_y1, 95.0);
            let right_bright = region_bright_ratio(frame, &rect, 0.490, icon_y0, 0.550, icon_y1, 95.0);

            let txt_y0 = hy1 + 0.0497;
            let txt_y1 = (hy1 + 0.0787).min(0.995);
            let center_y = region_ratio(frame, &rect, 0.314, txt_y0, 0.349, txt_y1, is_yellow);
            let flank_l = region_ratio(frame, &rect, 0.285, txt_y0, 0.309, txt_y1, is_yellow);
            let flank_r = region_ratio(frame, &rect, 0.354, txt_y0, 0.378, txt_y1, is_yellow);
            let text_span = yellow_text_x_span(
                frame,
                &rect,
                0.250,
                hy1 + 0.045,
                0.415,
                (hy1 + 0.085).min(0.995),
            )
            .unwrap_or(0.0);

            let ncc_kansen = if txt_y1 - txt_y0 >= 0.02 {
                max_shifted_ncc(
                    frame,
                    &rect,
                    0.314,
                    txt_y0,
                    0.349,
                    txt_y1,
                    &TPL_KANSEN,
                    TPL_KANSEN_W,
                    TPL_KANSEN_H,
                    0.002,
                    &is_yellow,
                )
            } else {
                0.0
            };

            let icons_occupied = (left_bright >= 0.05 || left_std >= 25.0)
                && (right_bright >= 0.05 || right_std >= 25.0)
                && left_std >= 22.0
                && right_std >= 22.0;
            // Strict 5-layer guard so "エントリー" (span ~0.078) / "待機中" / empty seats can NEVER match
            let can_spectate = icons_occupied
                && flank_l < 0.025
                && flank_r < 0.025
                && center_y >= 0.22
                && (0.018..=0.048).contains(&text_span)
                && ncc_kansen >= 0.52;

            tables.push(TableStatus {
                index: idx,
                can_spectate,
                click_nx: 0.3315,
                click_ny: (hy1 + 0.0642).min(0.985),
                left_icon_std: left_std,
                right_icon_std: right_std,
                left_icon_bright: left_bright,
                right_icon_bright: right_bright,
                text_x_span: text_span,
                center_yellow: center_y,
                flank_l_yellow: flank_l,
                flank_r_yellow: flank_r,
                ncc_kansen,
            });
        }
        return DetectionResult {
            rect,
            state: ScreenState::Room { tables },
        };
    }

    // 6. FriendList (right dark-navy drawer with header "フォロー" + add-friend button)
    let fl_nav = region_ratio(frame, &rect, 0.580, 0.010, 0.830, 0.080, is_dark_navy_drawer);
    let fl_header_w = region_ratio(frame, &rect, 0.585, 0.030, 0.680, 0.070, is_white);
    let fl_add_btn_w = region_ratio(frame, &rect, 0.840, 0.015, 0.960, 0.080, is_white);
    let fl_deck_w = region_ratio(frame, &rect, 0.070, 0.270, 0.145, 0.305, is_white);
    let fl_solo_w = region_ratio(frame, &rect, 0.070, 0.335, 0.145, 0.370, is_white);
    if fl_nav >= 0.78
        && fl_header_w >= 0.025
        && fl_add_btn_w >= 0.015
        && fl_deck_w < 0.05
        && fl_solo_w < 0.05
    {
        let rows = detect_friend_rows(frame, &rect);
        return DetectionResult {
            rect,
            state: ScreenState::FriendList { rows },
        };
    }

    // 7. Home (DUEL / DECK / SOLO / SHOP + top-right friend icon)
    let home_duel = region_ratio(frame, &rect, 0.070, 0.165, 0.195, 0.220, is_white);
    let home_deck = region_ratio(frame, &rect, 0.070, 0.270, 0.145, 0.305, is_white);
    let home_solo = region_ratio(frame, &rect, 0.070, 0.335, 0.145, 0.370, is_white);
    let home_ybar = region_ratio(frame, &rect, 0.059, 0.165, 0.067, 0.220, is_yellow);
    if home_duel >= 0.15 && home_deck >= 0.08 && home_solo >= 0.08 && home_ybar >= 0.03 {
        let friend_gold = region_ratio(frame, &rect, 0.880, 0.020, 0.912, 0.055, is_gold_sword);
        return DetectionResult {
            rect,
            state: ScreenState::Home {
                friend_dueling: friend_gold >= 0.008,
            },
        };
    }

    DetectionResult {
        rect,
        state: ScreenState::Unknown,
    }
}

fn detect_friend_rows(frame: &Frame, rect: &ContentRect) -> Vec<FriendRow> {
    let steps = 288usize;
    let mut rows = Vec::new();
    let mut in_row = false;
    let mut start = 0usize;
    let start_step = (0.18 * steps as f64).floor() as usize;
    let end_step = (0.95 * steps as f64).ceil() as usize;

    for s in start_step..end_step.min(steps) {
        let ny = (s as f64 + 0.5) / steps as f64;
        let mut has_green = false;
        for c in 0..8 {
            let nx = 0.583 + (0.592 - 0.583) * (c as f64 + 0.5) / 8.0;
            let (r, g, b) = rect.sample_rgb(frame, nx, ny);
            if is_green_bar(r, g, b) {
                has_green = true;
                break;
            }
        }
        if has_green && !in_row {
            start = s;
            in_row = true;
        } else if !has_green && in_row {
            let y0 = start as f64 / steps as f64;
            let y1 = s as f64 / steps as f64;
            let h = y1 - y0;
            if (0.032..=0.085).contains(&h) {
                let gold_sword = region_ratio(frame, rect, 0.870, y0, 0.900, y1, is_gold_sword);
                rows.push(FriendRow {
                    index: (rows.len() + 1) as u8,
                    y0,
                    y1,
                    click_nx: 0.740,
                    click_ny: (y0 + y1) * 0.5,
                    in_duel: gold_sword >= 0.015,
                    gold_sword,
                    signature: FriendSignature::from_row(frame, rect, y0, y1),
                });
            }
            in_row = false;
        }
    }
    if in_row {
        let y0 = start as f64 / steps as f64;
        let y1 = end_step.min(steps) as f64 / steps as f64;
        let h = y1 - y0;
        if (0.032..=0.085).contains(&h) {
            let gold_sword = region_ratio(frame, rect, 0.870, y0, 0.900, y1, is_gold_sword);
            rows.push(FriendRow {
                index: (rows.len() + 1) as u8,
                y0,
                y1,
                click_nx: 0.740,
                click_ny: (y0 + y1) * 0.5,
                in_duel: gold_sword >= 0.015,
                gold_sword,
                signature: FriendSignature::from_row(frame, rect, y0, y1),
            });
        }
    }
    rows
}

fn detect_table_headers(frame: &Frame, rect: &ContentRect) -> Vec<(f64, f64)> {
    let steps = 288usize;
    let mut bars = Vec::new();
    let mut in_bar = false;
    let mut start = 0usize;

    for s in 0..steps {
        let ny = (s as f64 + 0.5) / steps as f64;
        let mut sum = 0.0;
        let cols = 32usize;
        for c in 0..cols {
            let nx = 0.15 + (0.58 - 0.15) * (c as f64 + 0.5) / cols as f64;
            let (r, g, b) = rect.sample_rgb(frame, nx, ny);
            sum += (r as f64 + g as f64 + b as f64) / 3.0;
        }
        let mean = sum / cols as f64;
        if mean > 170.0 && !in_bar {
            start = s;
            in_bar = true;
        } else if mean <= 170.0 && in_bar {
            let y0 = start as f64 / steps as f64;
            let y1 = s as f64 / steps as f64;
            let h = y1 - y0;
            if (0.018..=0.060).contains(&h) {
                bars.push((y0, y1));
            }
            in_bar = false;
        }
    }
    bars
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::Path;

    fn load_ppm_as_frame(path: &Path) -> Frame {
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
        // Skip single whitespace byte after maxval
        idx += 1;
        assert_eq!(tokens[0], "P6");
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
        Frame {
            width: w,
            height: h,
            bgra,
        }
    }

    #[test]
    fn detect_all_30_screenshot_variants() {
        let Ok(dir_str) = std::env::var("MD_TEST_PPM_DIR") else {
            return;
        };
        let dir = Path::new(&dir_str);
        if !dir.exists() {
            return;
        }

        let variants = [
            "1024x576",
            "1920x1080",
            "1280x720",
            "2560x1440",
            "1920x1200",
            "2560x1080",
        ];

        for v in variants {
            // room
            let f = load_ppm_as_frame(&dir.join(format!("room_{}.ppm", v)));
            let r = detect_screen(&f);
            match &r.state {
                ScreenState::Room { tables } => {
                    assert_eq!(tables.len(), 4, "room {} table count", v);
                    assert!(
                        tables[0].can_spectate,
                        "room {} TABLE1 should be spectatable: {:?}",
                        v, tables[0]
                    );
                    for i in 1..4 {
                        assert!(
                            !tables[i].can_spectate,
                            "room {} TABLE{} should NOT be spectatable: {:?}",
                            v,
                            i + 1,
                            tables[i]
                        );
                    }
                }
                other => panic!("room {} expected Room, got {:?} (rect={:?})", v, other, r.rect),
            }

            // dialog
            let f = load_ppm_as_frame(&dir.join(format!("dialog_{}.ppm", v)));
            let r = detect_screen(&f);
            assert!(
                matches!(r.state, ScreenState::SpectateDialog),
                "dialog {} got {:?} (rect={:?})",
                v,
                r.state,
                r.rect
            );

            // duel_nolog
            let f = load_ppm_as_frame(&dir.join(format!("duel_nolog_{}.ppm", v)));
            let r = detect_screen(&f);
            match &r.state {
                ScreenState::InDuel {
                    log_state,
                    ncc_closed,
                    ncc_open,
                    speed_active,
                } => {
                    assert_eq!(
                        *log_state,
                        LogButtonState::Closed,
                        "duel_nolog {} closed={} open={}",
                        v,
                        ncc_closed,
                        ncc_open
                    );
                    assert!(!*speed_active, "duel_nolog {} speed should be inactive", v);
                }
                other => panic!("duel_nolog {} got {:?} (rect={:?})", v, other, r.rect),
            }

            // duel_log
            let f = load_ppm_as_frame(&dir.join(format!("duel_log_{}.ppm", v)));
            let r = detect_screen(&f);
            match &r.state {
                ScreenState::InDuel {
                    log_state,
                    ncc_closed,
                    ncc_open,
                    speed_active,
                } => {
                    assert_eq!(
                        *log_state,
                        LogButtonState::Open,
                        "duel_log {} closed={} open={}",
                        v,
                        ncc_closed,
                        ncc_open
                    );
                    assert!(!*speed_active, "duel_log {} speed should be inactive", v);
                }
                other => panic!("duel_log {} got {:?} (rect={:?})", v, other, r.rect),
            }

            // duel_speed_on (real screenshot with speed >> ON and log panel open)
            let f = load_ppm_as_frame(&dir.join(format!("duel_speed_on_{}.ppm", v)));
            let r = detect_screen(&f);
            match &r.state {
                ScreenState::InDuel {
                    log_state,
                    ncc_closed,
                    ncc_open,
                    speed_active,
                } => {
                    assert_eq!(
                        *log_state,
                        LogButtonState::Open,
                        "duel_speed_on {} closed={} open={}",
                        v,
                        ncc_closed,
                        ncc_open
                    );
                    assert!(*speed_active, "duel_speed_on {} speed should be ACTIVE", v);
                }
                other => panic!("duel_speed_on {} got {:?} (rect={:?})", v, other, r.rect),
            }

            // finished
            let f = load_ppm_as_frame(&dir.join(format!("finished_{}.ppm", v)));
            let r = detect_screen(&f);
            assert!(
                matches!(r.state, ScreenState::Finished),
                "finished {} got {:?} (rect={:?})",
                v,
                r.state,
                r.rect
            );

            // home
            let f = load_ppm_as_frame(&dir.join(format!("home_{}.ppm", v)));
            let r = detect_screen(&f);
            assert!(
                matches!(r.state, ScreenState::Home { .. }),
                "home {} got {:?} (rect={:?})",
                v,
                r.state,
                r.rect
            );

            // flist
            let f = load_ppm_as_frame(&dir.join(format!("flist_{}.ppm", v)));
            let r = detect_screen(&f);
            match &r.state {
                ScreenState::FriendList { rows } => {
                    assert_eq!(rows.len(), 7, "flist {} row count: {:?}", v, rows);
                    assert!(rows[0].in_duel, "flist {} row1 in_duel: {:?}", v, rows[0]);
                    assert!(rows[1].in_duel, "flist {} row2 in_duel: {:?}", v, rows[1]);
                    for idx in 2..7 {
                        assert!(!rows[idx].in_duel, "flist {} row{} should NOT be in_duel: {:?}", v, idx + 1, rows[idx]);
                    }
                }
                other => panic!("flist {} got {:?} (rect={:?})", v, other, r.rect),
            }

            // fmodal
            let f = load_ppm_as_frame(&dir.join(format!("fmodal_{}.ppm", v)));
            let r = detect_screen(&f);
            assert!(
                matches!(r.state, ScreenState::FriendModal { can_spectate: true }),
                "fmodal {} got {:?} (rect={:?})",
                v,
                r.state,
                r.rect
            );

            // fdialog
            let f = load_ppm_as_frame(&dir.join(format!("fdialog_{}.ppm", v)));
            let r = detect_screen(&f);
            assert!(
                matches!(r.state, ScreenState::SpectateDialog),
                "fdialog {} got {:?} (rect={:?})",
                v,
                r.state,
                r.rect
            );

            // notice_ok (1-button "観戦できません" dialog)
            let f = load_ppm_as_frame(&dir.join(format!("notice_ok_{}.ppm", v)));
            let r = detect_screen(&f);
            assert!(
                matches!(r.state, ScreenState::NoticeOkDialog),
                "notice_ok {} got {:?} (rect={:?})",
                v,
                r.state,
                r.rect
            );

            // game_settings ("ゲーム設定" overlay)
            let f = load_ppm_as_frame(&dir.join(format!("game_settings_{}.ppm", v)));
            let r = detect_screen(&f);
            assert!(
                matches!(r.state, ScreenState::GameSettings),
                "game_settings {} got {:?} (rect={:?})",
                v,
                r.state,
                r.rect
            );

            // end_confirm ("観戦終了 / 観戦を終了しますか？" modal)
            let f = load_ppm_as_frame(&dir.join(format!("end_confirm_{}.ppm", v)));
            let r = detect_screen(&f);
            assert!(
                matches!(r.state, ScreenState::EndSpectateConfirm),
                "end_confirm {} got {:?} (rect={:?})",
                v,
                r.state,
                r.rect
            );

            // finished_hover1 & finished_hover2 (real hovered OK button screenshots)
            for hover_name in ["finished_hover1", "finished_hover2"] {
                let f = load_ppm_as_frame(&dir.join(format!("{}_{}.ppm", hover_name, v)));
                let r = detect_screen(&f);
                assert!(
                    matches!(r.state, ScreenState::Finished),
                    "{} {} got {:?} (rect={:?})",
                    hover_name,
                    v,
                    r.state,
                    r.rect
                );
            }

            // server_error_retry ("! エラー / ゲームサーバーからの応答がありませんでした / 再起動 | リトライ")
            let f = load_ppm_as_frame(&dir.join(format!("server_error_retry_{}.ppm", v)));
            let r = detect_screen(&f);
            assert!(
                matches!(r.state, ScreenState::ServerErrorRetry),
                "server_error_retry {} got {:?} (rect={:?})",
                v,
                r.state,
                r.rect
            );

            // notice_ok_room (stream-captured "観戦できません / OK" over Room Match)
            let f = load_ppm_as_frame(&dir.join(format!("notice_ok_room_{}.ppm", v)));
            let r = detect_screen(&f);
            assert!(
                matches!(r.state, ScreenState::NoticeOkDialog),
                "notice_ok_room {} got {:?} (rect={:?})",
                v,
                r.state,
                r.rect
            );
        }

        // Live 1920x1080 room (real Master Duel capture)
        let live_room = dir.join("live_room_1920x1080.ppm");
        if live_room.exists() {
            let f = load_ppm_as_frame(&live_room);
            let r = detect_screen(&f);
            match &r.state {
                ScreenState::Room { tables } => {
                    assert_eq!(tables.len(), 4);
                    assert!(
                        tables[0].can_spectate,
                        "live room TABLE1 should be spectatable: {:?}",
                        tables[0]
                    );
                    for i in 1..4 {
                        assert!(
                            !tables[i].can_spectate,
                            "live room TABLE{} must NEVER match spectate: {:?}",
                            i + 1,
                            tables[i]
                        );
                    }
                }
                other => panic!("live_room expected Room, got {:?}", other),
            }
        }

        // Negative test: "テーブルを離れますがよろしいですか？" must NOT match Room or SpectateDialog
        let live_leave = dir.join("live_leave_dialog_1920x1080.ppm");
        if live_leave.exists() {
            let f = load_ppm_as_frame(&live_leave);
            let r = detect_screen(&f);
            assert!(
                matches!(r.state, ScreenState::Unknown),
                "leave-table dialog must be Unknown, got {:?}",
                r.state
            );
        }

        // Negative test: Room where TABLE1 has both player icons but shows dim "エントリー"
        let live_full_entry = dir.join("live_full_entry_1920x1080.ppm");
        if live_full_entry.exists() {
            let f = load_ppm_as_frame(&live_full_entry);
            let r = detect_screen(&f);
            match &r.state {
                ScreenState::Room { tables } => {
                    assert_eq!(tables.len(), 4);
                    for t in tables {
                        assert!(
                            !t.can_spectate,
                            "full-entry room TABLE{} must NEVER match spectate: {:?}",
                            t.index, t
                        );
                    }
                }
                other => panic!("live_full_entry expected Room, got {:?}", other),
            }
        }
    }

    #[test]
    fn friend_signature_matches_same_and_separates_different() {
        let Ok(dir_str) = std::env::var("MD_TEST_PPM_DIR") else {
            return;
        };
        let dir = Path::new(&dir_str);
        let p1 = dir.join("flist_1024x576.ppm");
        let p2 = dir.join("flist_1920x1080.ppm");
        if !p1.exists() || !p2.exists() {
            return;
        }
        let f1 = load_ppm_as_frame(&p1);
        let f2 = load_ppm_as_frame(&p2);
        let rows1 = match detect_screen(&f1).state {
            ScreenState::FriendList { rows } => rows,
            other => panic!("expected FriendList, got {:?}", other),
        };
        let rows2 = match detect_screen(&f2).state {
            ScreenState::FriendList { rows } => rows,
            other => panic!("expected FriendList, got {:?}", other),
        };
        assert_eq!(rows1.len(), 7);
        assert_eq!(rows2.len(), 7);
        for i in 0..7 {
            assert!(
                rows1[i].signature.is_same_player(&rows2[i].signature),
                "same friend row {} failed across resolutions",
                i + 1
            );
            for j in 0..7 {
                if i != j {
                    assert!(
                        !rows1[i].signature.is_same_player(&rows2[j].signature),
                        "different friends {} vs {} falsely matched",
                        i + 1,
                        j + 1
                    );
                }
            }
        }
    }

    #[test]
    fn duel_board_snapshot_change_detection() {
        let w = 320usize;
        let h = 180usize;
        let make_frame = |fill: (u8, u8, u8)| -> Frame {
            let mut bgra = Vec::with_capacity(w * h * 4);
            for _ in 0..(w * h) {
                bgra.push(fill.2);
                bgra.push(fill.1);
                bgra.push(fill.0);
                bgra.push(255);
            }
            Frame {
                width: w,
                height: h,
                bgra,
            }
        };
        let rect = ContentRect {
            x: 0.0,
            y: 0.0,
            w: w as f64,
            h: h as f64,
        };
        let set_box = |f: &mut Frame, x0: f64, y0: f64, x1: f64, y1: f64, rgb: (u8, u8, u8)| {
            let px0 = (x0 * w as f64) as usize;
            let px1 = ((x1 * w as f64) as usize).min(w);
            let py0 = (y0 * h as f64) as usize;
            let py1 = ((y1 * h as f64) as usize).min(h);
            for py in py0..py1 {
                for px in px0..px1 {
                    let idx = (py * w + px) * 4;
                    f.bgra[idx] = rgb.2;
                    f.bgra[idx + 1] = rgb.1;
                    f.bgra[idx + 2] = rgb.0;
                }
            }
        };

        let base = make_frame((60, 80, 100));
        let snap_base = DuelBoardSnapshot::capture(&base, &rect, true);

        // Identical frame
        assert!(!snap_base.has_significant_change(&snap_base));

        // Small +-3 jitter
        let jitter = make_frame((63, 77, 102));
        let snap_jitter = DuelBoardSnapshot::capture(&jitter, &rect, true);
        assert!(!snap_base.has_significant_change(&snap_jitter));

        // Spectator counter & left mate area changes are ignored
        let mut edge = base.clone();
        set_box(&mut edge, 0.01, 0.01, 0.14, 0.10, (255, 255, 255));
        set_box(&mut edge, 0.01, 0.35, 0.14, 0.65, (255, 0, 0));
        let snap_edge = DuelBoardSnapshot::capture(&edge, &rect, true);
        assert!(!snap_base.has_significant_change(&snap_edge));

        // Board cell change triggers
        let mut card = base.clone();
        set_box(&mut card, 0.45, 0.40, 0.52, 0.55, (240, 220, 120));
        let snap_card = DuelBoardSnapshot::capture(&card, &rect, true);
        assert!(snap_base.has_significant_change(&snap_card));

        // LP zone change triggers
        let mut lp = base.clone();
        set_box(&mut lp, 0.84, 0.06, 0.90, 0.09, (255, 255, 255));
        let snap_lp = DuelBoardSnapshot::capture(&lp, &rect, true);
        assert!(snap_base.has_significant_change(&snap_lp));

        // Log panel change triggers when include_log == true
        let mut log_f = base.clone();
        set_box(&mut log_f, 0.84, 0.30, 0.96, 0.45, (210, 210, 210));
        let snap_log = DuelBoardSnapshot::capture(&log_f, &rect, true);
        assert!(snap_base.has_significant_change(&snap_log));

        // Also check real duel_nolog vs duel_log if local PPMs exist
        if let Ok(dir_str) = std::env::var("MD_TEST_PPM_DIR") {
            let dir = Path::new(&dir_str);
            let p1 = dir.join("duel_nolog_1920x1080.ppm");
            let p2 = dir.join("duel_log_1920x1080.ppm");
            if p1.exists() && p2.exists() {
                let f1 = load_ppm_as_frame(&p1);
                let f2 = load_ppm_as_frame(&p2);
                let r1 = detect_screen(&f1).rect;
                let r2 = detect_screen(&f2).rect;
                let s1 = DuelBoardSnapshot::capture(&f1, &r1, false);
                let s2 = DuelBoardSnapshot::capture(&f2, &r2, false);
                assert!(s1.has_significant_change(&s2));
            }
        }
    }

    #[test]
    fn finished_and_dialogs_detected_when_hovered() {
        let paint_rect = |f: &mut Frame, x0: f64, y0: f64, x1: f64, y1: f64, rgb: (u8, u8, u8)| {
            let px0 = (x0 * f.width as f64) as usize;
            let px1 = ((x1 * f.width as f64) as usize).min(f.width);
            let py0 = (y0 * f.height as f64) as usize;
            let py1 = ((y1 * f.height as f64) as usize).min(f.height);
            for py in py0..py1 {
                for px in px0..px1 {
                    let idx = (py * f.width + px) * 4;
                    f.bgra[idx] = rgb.2;
                    f.bgra[idx + 1] = rgb.1;
                    f.bgra[idx + 2] = rgb.0;
                }
            }
        };

        // Synthetic translucent + glowing-lime-outline OK button on Finished screen
        let w = 320usize;
        let h = 180usize;
        let mut syn = Frame {
            width: w,
            height: h,
            bgra: vec![40u8; w * h * 4],
        };
        for p in syn.bgra.chunks_exact_mut(4) {
            p[0] = 60;
            p[1] = 70;
            p[2] = 50;
            p[3] = 255;
        }
        paint_rect(&mut syn, 0.375, 0.866, 0.625, 0.880, (140, 220, 40));
        paint_rect(&mut syn, 0.375, 0.916, 0.625, 0.930, (140, 220, 40));
        paint_rect(&mut syn, 0.485, 0.886, 0.515, 0.910, (230, 230, 80));
        assert!(matches!(detect_screen(&syn).state, ScreenState::Finished));

        let Ok(dir_str) = std::env::var("MD_TEST_PPM_DIR") else {
            return;
        };
        let dir = Path::new(&dir_str);

        // NoticeOkDialog with hovered translucent OK + glowing lime bottom border
        let p_notice = dir.join("notice_ok_1920x1080.ppm");
        if p_notice.exists() {
            let mut f = load_ppm_as_frame(&p_notice);
            paint_rect(&mut f, 0.425, 0.522, 0.575, 0.562, (60, 80, 90));
            paint_rect(&mut f, 0.493, 0.539, 0.504, 0.549, (230, 230, 80));
            paint_rect(&mut f, 0.425, 0.562, 0.575, 0.574, (140, 220, 40));
            assert!(matches!(
                detect_screen(&f).state,
                ScreenState::NoticeOkDialog
            ));
        }

        // EndSpectateConfirm with hovered translucent はい + glowing lime bottom border
        let p_ec = dir.join("end_confirm_1920x1080.ppm");
        if p_ec.exists() {
            let mut f = load_ppm_as_frame(&p_ec);
            paint_rect(&mut f, 0.520, 0.580, 0.670, 0.620, (55, 70, 80));
            paint_rect(&mut f, 0.520, 0.620, 0.670, 0.634, (140, 220, 40));
            assert!(matches!(
                detect_screen(&f).state,
                ScreenState::EndSpectateConfirm
            ));
        }
    }
}
