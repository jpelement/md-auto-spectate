use std::cell::RefCell;
use std::path::PathBuf;
use std::ptr::{null, null_mut};
use std::sync::OnceLock;

use crate::automation::{AutomationController, WM_APP_UPDATE};
use crate::config::{AppConfig, AppMode, ClickMode, FriendSelectMode, PlaybackMode, TableMode};
use crate::win32::*;

const ID_TAB_MODE: usize = 200;

const ID_RADIO_TABLE_AUTO: usize = 101;
const ID_RADIO_TABLE_SPEC: usize = 102;
const ID_COMBO_TABLE: usize = 103;

const ID_RADIO_FRIEND_RAND: usize = 120;
const ID_RADIO_FRIEND_NAME: usize = 121;
const ID_EDIT_FRIEND_NAME: usize = 122;
const ID_BTN_SCAN_FRIENDS: usize = 123;
const ID_COMBO_SCANNED_FRIENDS: usize = 124;
const ID_CHK_AVOID_CONSECUTIVE: usize = 125;
const ID_EDIT_FRIEND_REFRESH: usize = 126;
const ID_CHK_FRIEND_BACKOFF: usize = 127;
const ID_EDIT_FRIEND_BACKOFF_CNT: usize = 128;
const ID_EDIT_FRIEND_BACKOFF_MINS: usize = 129;

const ID_RADIO_PLAY_START: usize = 104;
const ID_RADIO_PLAY_CUR: usize = 105;
const ID_CHK_AUTO_LOG: usize = 106;
const ID_CHK_AUTO_SPEED: usize = 112;
const ID_CHK_AUTO_RECONNECT: usize = 115;
const ID_EDIT_FREEZE_SECS: usize = 116;
const ID_COMBO_RECONNECT_PLAY: usize = 117;
const ID_CHK_WAIT_ENTER: usize = 113;
const ID_CHK_WAIT_POINTER: usize = 114;
const ID_CHK_PREVENT_SLEEP: usize = 107;
const ID_COMBO_CLICK_MODE: usize = 108;

const ID_BTN_TOGGLE: usize = 109;
const ID_BTN_DIAG: usize = 110;
const ID_BTN_CLEAR: usize = 111;

const HOTKEY_TOGGLE_ID: i32 = 1;
const HOTKEY_STOP_ID: i32 = 2;

const MAX_LOG_LINES: usize = 300;

struct AppUi {
    config_path: PathBuf,
    controller: AutomationController,
    font_normal: HFONT,
    font_bold: HFONT,
    lbl_run: HWND,
    lbl_win: HWND,
    lbl_screen: HWND,
    lbl_count: HWND,

    tab_mode: HWND,
    // Tab 0: Room Match controls
    room_controls: Vec<HWND>,
    radio_table_spec: HWND,
    combo_table: HWND,
    // Tab 1: Friend Spectate controls
    friend_controls: Vec<HWND>,
    radio_friend_name: HWND,
    edit_friend_name: HWND,
    btn_scan_friends: HWND,
    combo_scanned_friends: HWND,
    chk_avoid_consecutive: HWND,
    edit_friend_refresh: HWND,
    chk_friend_backoff: HWND,
    edit_friend_backoff_cnt: HWND,
    edit_friend_backoff_mins: HWND,
    scanned_friends: Vec<String>,

    // Shared controls
    radio_play_cur: HWND,
    chk_auto_log: HWND,
    chk_auto_speed: HWND,
    chk_auto_reconnect: HWND,
    edit_freeze_secs: HWND,
    combo_reconnect_play: HWND,
    chk_wait_enter: HWND,
    chk_wait_pointer: HWND,
    chk_prevent_sleep: HWND,
    combo_click_mode: HWND,
    btn_toggle: HWND,
    edit_log: HWND,
    log_lines: Vec<String>,
    suppress_events: bool,
}

thread_local! {
    static APP_UI: RefCell<Option<AppUi>> = const { RefCell::new(None) };
}

static CLASS_NAME: OnceLock<Vec<u16>> = OnceLock::new();

fn scale(px: i32, dpi: i32) -> i32 {
    (px * dpi + 48) / 96
}

fn create_child(
    parent: HWND,
    class: &str,
    text: &str,
    style: DWORD,
    ex_style: DWORD,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    id: usize,
    font: HFONT,
    dpi: i32,
) -> HWND {
    let cls = to_wide(class);
    let txt = to_wide(text);
    unsafe {
        let hwnd = CreateWindowExW(
            ex_style,
            cls.as_ptr(),
            txt.as_ptr(),
            WS_CHILD | WS_VISIBLE | style,
            scale(x, dpi),
            scale(y, dpi),
            scale(w, dpi),
            scale(h, dpi),
            parent,
            id as HMENU,
            get_module_handle(),
            null_mut(),
        );
        if !hwnd.is_null() && !font.is_null() {
            SendMessageW(hwnd, WM_SETFONT, font as WPARAM, 1);
        }
        hwnd
    }
}

fn set_text(hwnd: HWND, text: &str) {
    let w = to_wide(text);
    unsafe {
        SetWindowTextW(hwnd, w.as_ptr());
    }
}

fn get_text(hwnd: HWND) -> String {
    unsafe {
        let len = GetWindowTextLengthW(hwnd);
        if len <= 0 {
            return String::new();
        }
        let mut buf = vec![0u16; (len + 1) as usize];
        let copied = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
        if copied <= 0 {
            String::new()
        } else {
            String::from_utf16_lossy(&buf[..copied as usize])
        }
    }
}

fn set_checked(hwnd: HWND, checked: bool) {
    unsafe {
        SendMessageW(
            hwnd,
            BM_SETCHECK,
            if checked { BST_CHECKED } else { BST_UNCHECKED },
            0,
        );
    }
}

fn is_checked(hwnd: HWND) -> bool {
    unsafe { SendMessageW(hwnd, BM_GETCHECK, 0, 0) as usize == BST_CHECKED }
}

fn add_combo_items(hwnd: HWND, items: &[&str]) {
    for item in items {
        let w = to_wide(item);
        unsafe {
            SendMessageW(hwnd, CB_ADDSTRING, 0, w.as_ptr() as LPARAM);
        }
    }
}

fn set_combo_sel(hwnd: HWND, idx: i32) {
    unsafe {
        SendMessageW(hwnd, CB_SETCURSEL, idx as WPARAM, 0);
    }
}

fn get_combo_sel(hwnd: HWND) -> i32 {
    unsafe { SendMessageW(hwnd, CB_GETCURSEL, 0, 0) as i32 }
}

fn set_visible(hwnd: HWND, visible: bool) {
    unsafe {
        ShowWindow(hwnd, if visible { SW_SHOW } else { SW_HIDE });
    }
}

fn insert_tab_item(tab: HWND, index: usize, text: &str) {
    let mut w = to_wide(text);
    let item = TCITEMW {
        mask: TCIF_TEXT,
        dwState: 0,
        dwStateMask: 0,
        pszText: w.as_mut_ptr(),
        cchTextMax: w.len() as i32,
        iImage: -1,
        lParam: 0,
    };
    unsafe {
        SendMessageW(tab, TCM_INSERTITEMW, index, &item as *const TCITEMW as LPARAM);
    }
}

fn get_tab_sel(tab: HWND) -> i32 {
    unsafe { SendMessageW(tab, TCM_GETCURSEL, 0, 0) as i32 }
}

fn set_tab_sel(tab: HWND, idx: i32) {
    unsafe {
        SendMessageW(tab, TCM_SETCURSEL, idx as WPARAM, 0);
    }
}

impl AppUi {
    fn current_app_mode(&self) -> AppMode {
        if get_tab_sel(self.tab_mode) == 1 {
            AppMode::Friend
        } else {
            AppMode::Room
        }
    }

    fn update_tab_visibility(&self) {
        let is_friend = self.current_app_mode() == AppMode::Friend;
        for &h in &self.room_controls {
            set_visible(h, !is_friend);
        }
        for &h in &self.friend_controls {
            set_visible(h, is_friend);
        }
    }

    fn update_enable_states(&self, cfg: &AppConfig) {
        unsafe {
            EnableWindow(
                self.combo_table,
                if cfg.table_mode == TableMode::Specific {
                    TRUE
                } else {
                    FALSE
                },
            );
            let by_name = cfg.friend_select_mode == FriendSelectMode::ByName;
            EnableWindow(self.edit_friend_name, if by_name { TRUE } else { FALSE });
            EnableWindow(
                self.combo_scanned_friends,
                if by_name && !self.scanned_friends.is_empty() {
                    TRUE
                } else {
                    FALSE
                },
            );
            EnableWindow(self.btn_scan_friends, TRUE);
            let backoff_on = if cfg.friend_backoff_enabled { TRUE } else { FALSE };
            EnableWindow(self.edit_friend_backoff_cnt, backoff_on);
            EnableWindow(self.edit_friend_backoff_mins, backoff_on);
            let reconnect_on = if cfg.auto_reconnect_freeze { TRUE } else { FALSE };
            EnableWindow(self.edit_freeze_secs, reconnect_on);
            EnableWindow(self.combo_reconnect_play, reconnect_on);
        }
    }

    fn read_config_from_controls(&self) -> AppConfig {
        let app_mode = self.current_app_mode();
        let table_mode = if is_checked(self.radio_table_spec) {
            TableMode::Specific
        } else {
            TableMode::Auto
        };
        let target_table = (get_combo_sel(self.combo_table) + 1).clamp(1, 4) as u8;
        let friend_select_mode = if is_checked(self.radio_friend_name) {
            FriendSelectMode::ByName
        } else {
            FriendSelectMode::Random
        };
        let target_friend_name = get_text(self.edit_friend_name).trim().to_string();
        let avoid_consecutive_friend = is_checked(self.chk_avoid_consecutive);
        let (prev_refresh, prev_bo_cnt, prev_bo_mins, prev_freeze_secs, poll_interval_ms) = self
            .controller
            .shared
            .lock()
            .map(|s| {
                (
                    s.config.friend_refresh_secs,
                    s.config.friend_backoff_after_count,
                    s.config.friend_backoff_mins,
                    s.config.freeze_timeout_secs,
                    s.config.poll_interval_ms,
                )
            })
            .unwrap_or((20, 5, 10, 50, 350));
        let friend_refresh_secs = match get_text(self.edit_friend_refresh).trim().parse::<u64>() {
            Ok(v) if v >= 5 => v.clamp(5, 300),
            _ => prev_refresh,
        };
        let friend_backoff_enabled = is_checked(self.chk_friend_backoff);
        let friend_backoff_after_count =
            match get_text(self.edit_friend_backoff_cnt).trim().parse::<u32>() {
                Ok(v) if v >= 1 => v.clamp(1, 50),
                _ => prev_bo_cnt,
            };
        let friend_backoff_mins = match get_text(self.edit_friend_backoff_mins).trim().parse::<u64>()
        {
            Ok(v) if v >= 10 => v.clamp(10, 60),
            _ => prev_bo_mins,
        };
        let playback_mode = if is_checked(self.radio_play_cur) {
            PlaybackMode::FromCurrent
        } else {
            PlaybackMode::FromStart
        };
        let auto_open_log = is_checked(self.chk_auto_log);
        let auto_speed_up = is_checked(self.chk_auto_speed);
        let auto_reconnect_freeze = is_checked(self.chk_auto_reconnect);
        let freeze_raw = get_text(self.edit_freeze_secs).trim().to_string();
        let freeze_timeout_secs = match freeze_raw.parse::<u64>() {
            Ok(v) if v >= 15 => v.clamp(15, 300),
            _ => prev_freeze_secs,
        };
        let reconnect_playback_mode =
            PlaybackMode::from_reconnect_index(get_combo_sel(self.combo_reconnect_play));
        let wait_enter_while_typing = is_checked(self.chk_wait_enter);
        let wait_idle_while_pointing = is_checked(self.chk_wait_pointer);
        let prevent_sleep = is_checked(self.chk_prevent_sleep);
        let click_mode = ClickMode::from_index(get_combo_sel(self.combo_click_mode));

        AppConfig {
            app_mode,
            table_mode,
            target_table,
            friend_select_mode,
            target_friend_name,
            avoid_consecutive_friend,
            friend_refresh_secs,
            friend_backoff_enabled,
            friend_backoff_after_count,
            friend_backoff_mins,
            playback_mode,
            auto_open_log,
            auto_speed_up,
            auto_reconnect_freeze,
            freeze_timeout_secs,
            reconnect_playback_mode,
            wait_enter_while_typing,
            wait_idle_while_pointing,
            click_mode,
            prevent_sleep,
            poll_interval_ms,
        }
        .sanitized()
    }

    fn normalize_numeric_controls(&mut self) {
        let targets: &[(HWND, u64, u64, u64)] = &[
            (self.edit_freeze_secs, 50, 15, 300),
            (self.edit_friend_refresh, 20, 5, 300),
            (self.edit_friend_backoff_cnt, 5, 1, 50),
            (self.edit_friend_backoff_mins, 10, 10, 60),
        ];
        self.suppress_events = true;
        for &(hwnd, default_val, min_v, max_v) in targets {
            let raw = get_text(hwnd).trim().to_string();
            let normalized = match raw.parse::<u64>() {
                Ok(v) => v.clamp(min_v, max_v),
                Err(_) => default_val,
            };
            let normalized_str = normalized.to_string();
            if raw != normalized_str {
                set_text(hwnd, &normalized_str);
            }
        }
        self.suppress_events = false;
        self.apply_config_change();
    }

    fn apply_config_change(&mut self) {
        if self.suppress_events {
            return;
        }
        let cfg = self.read_config_from_controls();
        self.update_enable_states(&cfg);
        if let Ok(mut s) = self.controller.shared.lock() {
            s.config = cfg.clone();
        }
        let running = self.controller.is_running();
        set_prevent_sleep(running && cfg.prevent_sleep);
        let _ = cfg.save_to_path(&self.config_path);
    }

    fn on_tab_changed(&mut self) {
        if self.controller.is_running() {
            self.controller
                .stop("タブを切り替えたため自動観戦を停止しました。");
            set_prevent_sleep(false);
        }
        self.update_tab_visibility();
        self.apply_config_change();
        self.refresh_from_shared();
    }

    fn on_pick_scanned_friend(&mut self) {
        let idx = get_combo_sel(self.combo_scanned_friends);
        if idx >= 0 && (idx as usize) < self.scanned_friends.len() {
            let picked = self.scanned_friends[idx as usize].clone();
            self.suppress_events = true;
            set_text(self.edit_friend_name, &picked);
            self.suppress_events = false;
            self.apply_config_change();
        }
    }

    fn update_scanned_friends_combo(&mut self, names: Vec<String>) {
        self.scanned_friends = names;
        unsafe {
            SendMessageW(self.combo_scanned_friends, CB_RESETCONTENT, 0, 0);
        }
        let refs: Vec<&str> = self.scanned_friends.iter().map(|s| s.as_str()).collect();
        if refs.is_empty() {
            add_combo_items(self.combo_scanned_friends, &["（読取結果なし）"]);
            set_combo_sel(self.combo_scanned_friends, 0);
        } else {
            add_combo_items(self.combo_scanned_friends, &refs);
            set_combo_sel(self.combo_scanned_friends, 0);
        }
        let cfg = self.read_config_from_controls();
        self.update_enable_states(&cfg);
    }

    fn toggle_running(&mut self) {
        if self.controller.is_running() {
            self.controller.stop("自動観戦を停止しました。");
            set_prevent_sleep(false);
        } else {
            let cfg = self.read_config_from_controls();
            if cfg.app_mode == AppMode::Friend
                && cfg.friend_select_mode == FriendSelectMode::ByName
                && cfg.target_friend_name.trim().is_empty()
            {
                if let Ok(mut s) = self.controller.shared.lock() {
                    s.push_log("フレンド名を指定してください（または「ランダム」を選んでください）。".to_string());
                }
                self.refresh_from_shared();
                return;
            }
            set_prevent_sleep(cfg.prevent_sleep);
            self.controller.start();
        }
        self.refresh_from_shared();
    }

    fn emergency_stop(&mut self) {
        if self.controller.is_running() {
            self.controller
                .stop("緊急停止 (F9) により自動観戦を停止しました。");
            set_prevent_sleep(false);
        } else if let Ok(mut s) = self.controller.shared.lock() {
            s.push_log("現在は停止中です。".to_string());
        }
        self.refresh_from_shared();
    }

    fn append_log_lines(&mut self, lines: Vec<String>) {
        if lines.is_empty() {
            return;
        }
        for line in lines {
            self.log_lines.push(line);
        }
        if self.log_lines.len() > MAX_LOG_LINES {
            let excess = self.log_lines.len() - MAX_LOG_LINES;
            self.log_lines.drain(0..excess);
        }
        let joined = self.log_lines.join("\r\n") + "\r\n";
        set_text(self.edit_log, &joined);
        unsafe {
            let len = GetWindowTextLengthW(self.edit_log) as WPARAM;
            SendMessageW(self.edit_log, EM_SETSEL, len, len as LPARAM);
            SendMessageW(self.edit_log, EM_SCROLLCARET, 0, 0);
        }
    }

    fn clear_logs(&mut self) {
        self.log_lines.clear();
        set_text(self.edit_log, "");
    }

    fn refresh_from_shared(&mut self) {
        let running = self.controller.is_running();
        let snap = match self.controller.shared.lock() {
            Ok(mut s) => s.take_snapshot(running),
            Err(_) => return,
        };

        if snap.running {
            set_text(self.lbl_run, "稼働中（自動観戦ON）");
            set_text(self.btn_toggle, "停止 (F8)");
        } else {
            set_text(self.lbl_run, "停止中");
            set_text(self.btn_toggle, "自動観戦を開始 (F8)");
        }
        set_text(self.lbl_win, &snap.window_status);
        set_text(self.lbl_screen, &snap.screen_status);
        set_text(self.lbl_count, &format!("{} 回", snap.spectate_count));

        if let Some(friends) = snap.scanned_friends_update {
            self.update_scanned_friends_combo(friends);
        }

        if !snap.pending_logs.is_empty() {
            self.append_log_lines(snap.pending_logs);
        }
    }
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: UINT,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_CTLCOLORSTATIC => {
            let hdc = wparam as HDC;
            SetBkMode(hdc, TRANSPARENT);
            SetTextColor(hdc, GetSysColor(8));
            return GetSysColorBrush(COLOR_BTNFACE as i32) as LRESULT;
        }
        WM_NOTIFY => {
            if lparam != 0 {
                let nmhdr = &*(lparam as *const NMHDR);
                if nmhdr.idFrom == ID_TAB_MODE && nmhdr.code == TCN_SELCHANGE {
                    APP_UI.with(|cell| {
                        if let Ok(mut guard) = cell.try_borrow_mut() {
                            if let Some(ui) = guard.as_mut() {
                                ui.on_tab_changed();
                            }
                        }
                    });
                    return 0;
                }
            }
            return DefWindowProcW(hwnd, msg, wparam, lparam);
        }
        WM_COMMAND => {
            let id = loword_usize(wparam) as usize;
            let code = hiword_usize(wparam);
            const BN_CLICKED: u16 = 0;
            let handled = matches!(
                (id, code),
                (ID_RADIO_TABLE_AUTO, BN_CLICKED)
                    | (ID_RADIO_TABLE_SPEC, BN_CLICKED)
                    | (ID_RADIO_FRIEND_RAND, BN_CLICKED)
                    | (ID_RADIO_FRIEND_NAME, BN_CLICKED)
                    | (ID_CHK_AVOID_CONSECUTIVE, BN_CLICKED)
                    | (ID_CHK_FRIEND_BACKOFF, BN_CLICKED)
                    | (ID_RADIO_PLAY_START, BN_CLICKED)
                    | (ID_RADIO_PLAY_CUR, BN_CLICKED)
                    | (ID_CHK_AUTO_LOG, BN_CLICKED)
                    | (ID_CHK_AUTO_SPEED, BN_CLICKED)
                    | (ID_CHK_AUTO_RECONNECT, BN_CLICKED)
                    | (ID_CHK_WAIT_ENTER, BN_CLICKED)
                    | (ID_CHK_WAIT_POINTER, BN_CLICKED)
                    | (ID_CHK_PREVENT_SLEEP, BN_CLICKED)
                    | (ID_COMBO_TABLE, CBN_SELCHANGE)
                    | (ID_COMBO_RECONNECT_PLAY, CBN_SELCHANGE)
                    | (ID_COMBO_CLICK_MODE, CBN_SELCHANGE)
                    | (ID_COMBO_SCANNED_FRIENDS, CBN_SELCHANGE)
                    | (ID_EDIT_FRIEND_NAME, EN_CHANGE)
                    | (ID_EDIT_FRIEND_REFRESH, EN_CHANGE)
                    | (ID_EDIT_FRIEND_REFRESH, EN_KILLFOCUS)
                    | (ID_EDIT_FRIEND_BACKOFF_CNT, EN_CHANGE)
                    | (ID_EDIT_FRIEND_BACKOFF_CNT, EN_KILLFOCUS)
                    | (ID_EDIT_FRIEND_BACKOFF_MINS, EN_CHANGE)
                    | (ID_EDIT_FRIEND_BACKOFF_MINS, EN_KILLFOCUS)
                    | (ID_EDIT_FREEZE_SECS, EN_CHANGE)
                    | (ID_EDIT_FREEZE_SECS, EN_KILLFOCUS)
                    | (ID_BTN_SCAN_FRIENDS, BN_CLICKED)
                    | (ID_BTN_TOGGLE, BN_CLICKED)
                    | (ID_BTN_DIAG, BN_CLICKED)
                    | (ID_BTN_CLEAR, BN_CLICKED)
            );
            if !handled {
                return DefWindowProcW(hwnd, msg, wparam, lparam);
            }
            APP_UI.with(|cell| {
                if let Ok(mut guard) = cell.try_borrow_mut() {
                    if let Some(ui) = guard.as_mut() {
                        match (id, code) {
                            (
                                ID_EDIT_FREEZE_SECS
                                | ID_EDIT_FRIEND_REFRESH
                                | ID_EDIT_FRIEND_BACKOFF_CNT
                                | ID_EDIT_FRIEND_BACKOFF_MINS,
                                EN_KILLFOCUS,
                            ) => ui.normalize_numeric_controls(),
                            (ID_COMBO_SCANNED_FRIENDS, _) => ui.on_pick_scanned_friend(),
                            (ID_BTN_SCAN_FRIENDS, _) => ui.controller.scan_friends_now(),
                            (ID_BTN_TOGGLE, _) => ui.toggle_running(),
                            (ID_BTN_DIAG, _) => ui.controller.diagnose_now(),
                            (ID_BTN_CLEAR, _) => ui.clear_logs(),
                            (
                                ID_RADIO_TABLE_AUTO
                                | ID_RADIO_TABLE_SPEC
                                | ID_RADIO_FRIEND_RAND
                                | ID_RADIO_FRIEND_NAME
                                | ID_CHK_AVOID_CONSECUTIVE
                                | ID_CHK_FRIEND_BACKOFF
                                | ID_RADIO_PLAY_START
                                | ID_RADIO_PLAY_CUR
                                | ID_CHK_AUTO_LOG
                                | ID_CHK_AUTO_SPEED
                                | ID_CHK_AUTO_RECONNECT
                                | ID_CHK_WAIT_ENTER
                                | ID_CHK_WAIT_POINTER
                                | ID_CHK_PREVENT_SLEEP
                                | ID_COMBO_TABLE
                                | ID_COMBO_RECONNECT_PLAY
                                | ID_COMBO_CLICK_MODE
                                | ID_EDIT_FRIEND_NAME
                                | ID_EDIT_FRIEND_REFRESH
                                | ID_EDIT_FRIEND_BACKOFF_CNT
                                | ID_EDIT_FRIEND_BACKOFF_MINS
                                | ID_EDIT_FREEZE_SECS,
                                _,
                            ) => ui.apply_config_change(),
                            _ => {}
                        }
                    }
                }
            });
            return 0;
        }
        WM_HOTKEY => {
            let hk_id = wparam as i32;
            APP_UI.with(|cell| {
                if let Ok(mut guard) = cell.try_borrow_mut() {
                    if let Some(ui) = guard.as_mut() {
                        match hk_id {
                            HOTKEY_TOGGLE_ID => ui.toggle_running(),
                            HOTKEY_STOP_ID => ui.emergency_stop(),
                            _ => {}
                        }
                    }
                }
            });
            return 0;
        }
        WM_APP_UPDATE => {
            APP_UI.with(|cell| {
                if let Ok(mut guard) = cell.try_borrow_mut() {
                    if let Some(ui) = guard.as_mut() {
                        ui.refresh_from_shared();
                    }
                }
            });
            return 0;
        }
        WM_CLOSE => {
            APP_UI.with(|cell| {
                if let Ok(mut guard) = cell.try_borrow_mut() {
                    if let Some(ui) = guard.as_mut() {
                        ui.normalize_numeric_controls();
                        let _ = ui.read_config_from_controls().save_to_path(&ui.config_path);
                        ui.controller.stop("アプリ終了のため停止しました。");
                        set_prevent_sleep(false);
                    }
                }
            });
            UnregisterHotKey(hwnd, HOTKEY_TOGGLE_ID);
            UnregisterHotKey(hwnd, HOTKEY_STOP_ID);
            DestroyWindow(hwnd);
            return 0;
        }
        WM_DESTROY => {
            APP_UI.with(|cell| {
                if let Ok(mut guard) = cell.try_borrow_mut() {
                    if let Some(ui) = guard.take() {
                        if !ui.font_normal.is_null() {
                            DeleteObject(ui.font_normal);
                        }
                        if !ui.font_bold.is_null() {
                            DeleteObject(ui.font_bold);
                        }
                    }
                }
            });
            PostQuitMessage(0);
            return 0;
        }
        _ => {}
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

pub fn run_app() {
    enable_per_monitor_dpi();
    init_common_controls();

    let dpi = get_system_dpi();
    let hinst = get_module_handle();
    let class_w = CLASS_NAME.get_or_init(|| to_wide("MDAutoSpectateMainWindow"));

    let wc = WNDCLASSEXW {
        cbSize: std::mem::size_of::<WNDCLASSEXW>() as UINT,
        style: CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: Some(wnd_proc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: hinst,
        hIcon: load_default_icon(),
        hCursor: load_default_cursor(),
        hbrBackground: unsafe { GetSysColorBrush(COLOR_BTNFACE as i32) },
        lpszMenuName: null(),
        lpszClassName: class_w.as_ptr(),
        hIconSm: null_mut(),
    };

    unsafe {
        if RegisterClassExW(&wc) == 0 {
            show_error_box("起動エラー", "ウィンドウクラスの登録に失敗しました。");
            return;
        }
    }

    let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
    let client_w = scale(540, dpi);
    let client_h = scale(790, dpi);
    let mut rc = RECT {
        left: 0,
        top: 0,
        right: client_w,
        bottom: client_h,
    };
    unsafe {
        AdjustWindowRectEx(&mut rc, style, FALSE, 0);
    }
    let win_w = rc.right - rc.left;
    let win_h = rc.bottom - rc.top;

    let title_w = to_wide(concat!("MD 自動観戦ツール v", env!("CARGO_PKG_VERSION")));
    let hwnd = unsafe {
        CreateWindowExW(
            0,
            class_w.as_ptr(),
            title_w.as_ptr(),
            style,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            win_w,
            win_h,
            null_mut(),
            null_mut(),
            hinst,
            null_mut(),
        )
    };

    if hwnd.is_null() {
        show_error_box("起動エラー", "メインウィンドウの作成に失敗しました。");
        return;
    }

    let font_normal = create_ui_font(9, FW_NORMAL, dpi);
    let font_bold = create_ui_font(9, FW_SEMIBOLD, dpi);

    let config_path = get_app_dir().join("config.json");
    let config = AppConfig::load_from_path(&config_path);

    // Status group
    create_child(hwnd, "BUTTON", "ステータス", BS_GROUPBOX, 0, 14, 8, 512, 98, 0, font_bold, dpi);
    create_child(hwnd, "STATIC", "稼働状態:", SS_LEFT, 0, 28, 28, 86, 18, 0, font_normal, dpi);
    let lbl_run = create_child(hwnd, "STATIC", "停止中", SS_LEFT, 0, 118, 28, 392, 18, 0, font_bold, dpi);
    create_child(hwnd, "STATIC", "ゲーム画面:", SS_LEFT, 0, 28, 47, 86, 18, 0, font_normal, dpi);
    let lbl_win = create_child(hwnd, "STATIC", "未検出（「今の画面を診断」で確認できます）", SS_LEFT, 0, 118, 47, 392, 18, 0, font_normal, dpi);
    create_child(hwnd, "STATIC", "認識画面:", SS_LEFT, 0, 28, 66, 86, 18, 0, font_normal, dpi);
    let lbl_screen = create_child(hwnd, "STATIC", "待機中", SS_LEFT, 0, 118, 66, 392, 18, 0, font_normal, dpi);
    create_child(hwnd, "STATIC", "観戦完了数:", SS_LEFT, 0, 28, 85, 86, 18, 0, font_normal, dpi);
    let lbl_count = create_child(hwnd, "STATIC", "0 回", SS_LEFT, 0, 118, 85, 392, 18, 0, font_normal, dpi);

    // Mode TabControl (header strip + page controls below)
    let tab_mode = create_child(
        hwnd,
        "SysTabControl32",
        "",
        WS_TABSTOP,
        0,
        14,
        112,
        512,
        184,
        ID_TAB_MODE,
        font_bold,
        dpi,
    );
    insert_tab_item(tab_mode, 0, "  ルームマッチ観戦  ");
    insert_tab_item(tab_mode, 1, "  フレンド観戦  ");

    // Tab 0: Room Match Controls (sibling windows placed inside the tab client area)
    let grp_room = create_child(hwnd, "BUTTON", "観戦する卓", BS_GROUPBOX, 0, 26, 142, 488, 92, 0, font_bold, dpi);
    let radio_table_auto = create_child(
        hwnd,
        "BUTTON",
        "自動選択（対戦中の卓を上から順）",
        BS_AUTORADIOBUTTON | WS_GROUP | WS_TABSTOP,
        0,
        40,
        166,
        280,
        22,
        ID_RADIO_TABLE_AUTO,
        font_normal,
        dpi,
    );
    let radio_table_spec = create_child(
        hwnd,
        "BUTTON",
        "特定の卓のみ：",
        BS_AUTORADIOBUTTON | WS_TABSTOP,
        0,
        40,
        196,
        118,
        22,
        ID_RADIO_TABLE_SPEC,
        font_normal,
        dpi,
    );
    let combo_table = create_child(
        hwnd,
        "COMBOBOX",
        "",
        CBS_DROPDOWNLIST | CBS_HASSTRINGS | WS_TABSTOP | WS_VSCROLL,
        0,
        160,
        194,
        126,
        140,
        ID_COMBO_TABLE,
        font_normal,
        dpi,
    );
    add_combo_items(combo_table, &["TABLE 1", "TABLE 2", "TABLE 3", "TABLE 4"]);
    let room_controls = vec![grp_room, radio_table_auto, radio_table_spec, combo_table];

    // Tab 1: Friend Spectate Controls
    let radio_friend_rand = create_child(
        hwnd,
        "BUTTON",
        "ランダム（対戦中のフレンドからランダム観戦）",
        BS_AUTORADIOBUTTON | WS_GROUP | WS_TABSTOP,
        0,
        28,
        144,
        360,
        22,
        ID_RADIO_FRIEND_RAND,
        font_normal,
        dpi,
    );
    let radio_friend_name = create_child(
        hwnd,
        "BUTTON",
        "フレンド名を指定（OCR読取・カンマ区切りで複数可）：",
        BS_AUTORADIOBUTTON | WS_TABSTOP,
        0,
        28,
        168,
        390,
        22,
        ID_RADIO_FRIEND_NAME,
        font_normal,
        dpi,
    );
    let edit_friend_name = create_child(
        hwnd,
        "EDIT",
        "",
        ES_AUTOHSCROLL | WS_TABSTOP | WS_BORDER,
        WS_EX_CLIENTEDGE,
        44,
        191,
        466,
        22,
        ID_EDIT_FRIEND_NAME,
        font_normal,
        dpi,
    );
    let btn_scan_friends = create_child(
        hwnd,
        "BUTTON",
        "今の画面から読取",
        BS_PUSHBUTTON | WS_TABSTOP,
        0,
        44,
        217,
        136,
        24,
        ID_BTN_SCAN_FRIENDS,
        font_normal,
        dpi,
    );
    let combo_scanned_friends = create_child(
        hwnd,
        "COMBOBOX",
        "",
        CBS_DROPDOWNLIST | CBS_HASSTRINGS | WS_TABSTOP | WS_VSCROLL,
        0,
        186,
        218,
        324,
        160,
        ID_COMBO_SCANNED_FRIENDS,
        font_normal,
        dpi,
    );
    add_combo_items(combo_scanned_friends, &["（フレンド一覧画面で読取ボタンを押すと表示されます）"]);
    set_combo_sel(combo_scanned_friends, 0);
    let chk_avoid_consecutive = create_child(
        hwnd,
        "BUTTON",
        "同じプレイヤーを連続で観戦しない（他にいなければ観戦）",
        BS_AUTOCHECKBOX | WS_TABSTOP,
        0,
        28,
        244,
        472,
        20,
        ID_CHK_AVOID_CONSECUTIVE,
        font_normal,
        dpi,
    );
    let lbl_fr_1 = create_child(hwnd, "STATIC", "更新間隔:", SS_LEFT, 0, 28, 270, 56, 18, 0, font_normal, dpi);
    let edit_friend_refresh = create_child(
        hwnd,
        "EDIT",
        "20",
        ES_NUMBER | ES_CENTER | WS_TABSTOP | WS_BORDER,
        WS_EX_CLIENTEDGE,
        86,
        268,
        40,
        22,
        ID_EDIT_FRIEND_REFRESH,
        font_normal,
        dpi,
    );
    let lbl_fr_2 = create_child(hwnd, "STATIC", "秒", SS_LEFT, 0, 130, 270, 18, 18, 0, font_normal, dpi);
    let chk_friend_backoff = create_child(
        hwnd,
        "BUTTON",
        "空振り",
        BS_AUTOCHECKBOX | WS_TABSTOP,
        0,
        154,
        269,
        64,
        20,
        ID_CHK_FRIEND_BACKOFF,
        font_normal,
        dpi,
    );
    let edit_friend_backoff_cnt = create_child(
        hwnd,
        "EDIT",
        "5",
        ES_NUMBER | ES_CENTER | WS_TABSTOP | WS_BORDER,
        WS_EX_CLIENTEDGE,
        220,
        268,
        34,
        22,
        ID_EDIT_FRIEND_BACKOFF_CNT,
        font_normal,
        dpi,
    );
    let lbl_fb_1 = create_child(hwnd, "STATIC", "回後は", SS_LEFT, 0, 258, 270, 42, 18, 0, font_normal, dpi);
    let edit_friend_backoff_mins = create_child(
        hwnd,
        "EDIT",
        "10",
        ES_NUMBER | ES_CENTER | WS_TABSTOP | WS_BORDER,
        WS_EX_CLIENTEDGE,
        302,
        268,
        36,
        22,
        ID_EDIT_FRIEND_BACKOFF_MINS,
        font_normal,
        dpi,
    );
    let lbl_fb_2 = create_child(hwnd, "STATIC", "分間隔に延長 (10〜60)", SS_LEFT, 0, 342, 270, 166, 18, 0, font_normal, dpi);
    let friend_controls = vec![
        radio_friend_rand,
        radio_friend_name,
        edit_friend_name,
        btn_scan_friends,
        combo_scanned_friends,
        chk_avoid_consecutive,
        lbl_fr_1,
        edit_friend_refresh,
        lbl_fr_2,
        chk_friend_backoff,
        edit_friend_backoff_cnt,
        lbl_fb_1,
        edit_friend_backoff_mins,
        lbl_fb_2,
    ];

    // Ensure tab control sits visually behind page controls
    unsafe {
        SetWindowPos(
            tab_mode,
            HWND_BOTTOM,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
    }

    // Shared settings group
    create_child(hwnd, "BUTTON", "観戦共通設定（ルーム・フレンド両対応）", BS_GROUPBOX, 0, 14, 302, 512, 276, 0, font_bold, dpi);
    create_child(hwnd, "STATIC", "再生位置:", SS_LEFT, 0, 28, 322, 74, 18, 0, font_normal, dpi);
    let radio_play_start = create_child(
        hwnd,
        "BUTTON",
        "はじめから",
        BS_AUTORADIOBUTTON | WS_GROUP | WS_TABSTOP,
        0,
        106,
        320,
        120,
        22,
        ID_RADIO_PLAY_START,
        font_normal,
        dpi,
    );
    let radio_play_cur = create_child(
        hwnd,
        "BUTTON",
        "現在のところから",
        BS_AUTORADIOBUTTON | WS_TABSTOP,
        0,
        240,
        320,
        160,
        22,
        ID_RADIO_PLAY_CUR,
        font_normal,
        dpi,
    );
    let chk_auto_log = create_child(
        hwnd,
        "BUTTON",
        "デュエル開始時に右下のログボタンを自動で開く",
        BS_AUTOCHECKBOX | WS_TABSTOP,
        0,
        28,
        346,
        440,
        20,
        ID_CHK_AUTO_LOG,
        font_normal,
        dpi,
    );
    let chk_auto_speed = create_child(
        hwnd,
        "BUTTON",
        "デュエル開始時に倍速ボタン (>>) を自動で押す",
        BS_AUTOCHECKBOX | WS_TABSTOP,
        0,
        28,
        368,
        440,
        20,
        ID_CHK_AUTO_SPEED,
        font_normal,
        dpi,
    );
    let chk_auto_reconnect = create_child(
        hwnd,
        "BUTTON",
        "観戦フリーズ時に自動再接続する",
        BS_AUTOCHECKBOX | WS_TABSTOP,
        0,
        28,
        390,
        230,
        20,
        ID_CHK_AUTO_RECONNECT,
        font_normal,
        dpi,
    );
    create_child(hwnd, "STATIC", "停止時間:", SS_LEFT, 0, 262, 391, 58, 18, 0, font_normal, dpi);
    let edit_freeze_secs = create_child(
        hwnd,
        "EDIT",
        "50",
        ES_NUMBER | ES_CENTER | WS_TABSTOP | WS_BORDER,
        WS_EX_CLIENTEDGE,
        322,
        388,
        46,
        22,
        ID_EDIT_FREEZE_SECS,
        font_normal,
        dpi,
    );
    create_child(hwnd, "STATIC", "秒 (15〜300)", SS_LEFT, 0, 372, 391, 100, 18, 0, font_normal, dpi);
    create_child(hwnd, "STATIC", "再接続時の再生位置:", SS_LEFT, 0, 44, 415, 122, 18, 0, font_normal, dpi);
    let combo_reconnect_play = create_child(
        hwnd,
        "COMBOBOX",
        "",
        CBS_DROPDOWNLIST | CBS_HASSTRINGS | WS_TABSTOP | WS_VSCROLL,
        0,
        170,
        412,
        170,
        100,
        ID_COMBO_RECONNECT_PLAY,
        font_normal,
        dpi,
    );
    add_combo_items(combo_reconnect_play, &["現在のところから", "はじめから"]);
    let chk_wait_enter = create_child(
        hwnd,
        "BUTTON",
        "キーボード入力中は操作を待機し、Enter 押下後に実行する",
        BS_AUTOCHECKBOX | WS_TABSTOP,
        0,
        28,
        442,
        472,
        20,
        ID_CHK_WAIT_ENTER,
        font_normal,
        dpi,
    );
    let chk_wait_pointer = create_child(
        hwnd,
        "BUTTON",
        "ペンタブ・マウス操作中は待機し、手を離してから実行する",
        BS_AUTOCHECKBOX | WS_TABSTOP,
        0,
        28,
        464,
        472,
        20,
        ID_CHK_WAIT_POINTER,
        font_normal,
        dpi,
    );
    let chk_prevent_sleep = create_child(
        hwnd,
        "BUTTON",
        "稼働中はPCのスリープ・画面OFFを防ぐ",
        BS_AUTOCHECKBOX | WS_TABSTOP,
        0,
        28,
        486,
        440,
        20,
        ID_CHK_PREVENT_SLEEP,
        font_normal,
        dpi,
    );
    create_child(hwnd, "STATIC", "裏画面での操作方式:", SS_LEFT, 0, 28, 512, 160, 18, 0, font_normal, dpi);
    let combo_click_mode = create_child(
        hwnd,
        "COMBOBOX",
        "",
        CBS_DROPDOWNLIST | CBS_HASSTRINGS | WS_TABSTOP | WS_VSCROLL,
        0,
        28,
        532,
        482,
        120,
        ID_COMBO_CLICK_MODE,
        font_normal,
        dpi,
    );
    add_combo_items(
        combo_click_mode,
        &[
            "裏監視＋一瞬だけ前面化してクリック・即復帰【推奨】",
            "前面表示中のみクリック（裏画面時は監視のみ）",
        ],
    );

    // Action buttons
    let btn_toggle = create_child(
        hwnd,
        "BUTTON",
        "自動観戦を開始 (F8)",
        BS_DEFPUSHBUTTON | WS_TABSTOP,
        0,
        14,
        586,
        204,
        32,
        ID_BTN_TOGGLE,
        font_bold,
        dpi,
    );
    create_child(
        hwnd,
        "BUTTON",
        "今の画面を診断",
        BS_PUSHBUTTON | WS_TABSTOP,
        0,
        228,
        586,
        148,
        32,
        ID_BTN_DIAG,
        font_normal,
        dpi,
    );
    create_child(
        hwnd,
        "BUTTON",
        "ログをクリア",
        BS_PUSHBUTTON | WS_TABSTOP,
        0,
        386,
        586,
        140,
        32,
        ID_BTN_CLEAR,
        font_normal,
        dpi,
    );

    // Log view
    create_child(hwnd, "STATIC", "動作ログ", SS_LEFT, 0, 14, 626, 120, 18, 0, font_bold, dpi);
    let edit_log = create_child(
        hwnd,
        "EDIT",
        "",
        ES_MULTILINE | ES_AUTOVSCROLL | ES_READONLY | WS_VSCROLL | WS_BORDER,
        WS_EX_CLIENTEDGE,
        14,
        644,
        512,
        104,
        0,
        font_normal,
        dpi,
    );
    unsafe {
        SendMessageW(edit_log, EM_LIMITTEXT, 200_000, 0);
    }

    // Footer note
    create_child(
        hwnd,
        "STATIC",
        "※裏画面で使う場合は、マスターデュエルを「最小化」せず他ウィンドウの後ろに置いてください。緊急停止: F9",
        SS_LEFT,
        0,
        14,
        754,
        512,
        28,
        0,
        font_normal,
        dpi,
    );

    // Apply initial config values
    set_tab_sel(
        tab_mode,
        if config.app_mode == AppMode::Friend { 1 } else { 0 },
    );
    set_checked(radio_table_auto, config.table_mode == TableMode::Auto);
    set_checked(radio_table_spec, config.table_mode == TableMode::Specific);
    set_combo_sel(combo_table, (config.target_table as i32 - 1).clamp(0, 3));

    set_checked(radio_friend_rand, config.friend_select_mode == FriendSelectMode::Random);
    set_checked(radio_friend_name, config.friend_select_mode == FriendSelectMode::ByName);
    set_text(edit_friend_name, &config.target_friend_name);
    set_checked(chk_avoid_consecutive, config.avoid_consecutive_friend);
    set_text(edit_friend_refresh, &config.friend_refresh_secs.to_string());
    set_checked(chk_friend_backoff, config.friend_backoff_enabled);
    set_text(
        edit_friend_backoff_cnt,
        &config.friend_backoff_after_count.to_string(),
    );
    set_text(
        edit_friend_backoff_mins,
        &config.friend_backoff_mins.to_string(),
    );

    set_checked(radio_play_start, config.playback_mode == PlaybackMode::FromStart);
    set_checked(radio_play_cur, config.playback_mode == PlaybackMode::FromCurrent);
    set_checked(chk_auto_log, config.auto_open_log);
    set_checked(chk_auto_speed, config.auto_speed_up);
    set_checked(chk_auto_reconnect, config.auto_reconnect_freeze);
    set_text(edit_freeze_secs, &config.freeze_timeout_secs.to_string());
    set_combo_sel(
        combo_reconnect_play,
        config.reconnect_playback_mode.to_reconnect_index(),
    );
    set_checked(chk_wait_enter, config.wait_enter_while_typing);
    set_checked(chk_wait_pointer, config.wait_idle_while_pointing);
    set_checked(chk_prevent_sleep, config.prevent_sleep);
    set_combo_sel(combo_click_mode, config.click_mode.to_index());

    let controller = AutomationController::new(config.clone());
    if let Ok(mut s) = controller.shared.lock() {
        s.set_notify_hwnd(hwnd);
        s.push_log("準備完了。タブを選んで「自動観戦を開始 (F8)」を押してください。".to_string());
    }

    let hk_f8 = unsafe { RegisterHotKey(hwnd, HOTKEY_TOGGLE_ID, 0, VK_F8) != FALSE };
    let hk_f9 = unsafe { RegisterHotKey(hwnd, HOTKEY_STOP_ID, 0, VK_F9) != FALSE };
    if !hk_f8 || !hk_f9 {
        if let Ok(mut s) = controller.shared.lock() {
            s.push_log("注意: F8/F9 ホットキーの一部が他アプリと競合しています。画面ボタンで操作してください。".to_string());
        }
    }

    APP_UI.with(|cell| {
        *cell.borrow_mut() = Some(AppUi {
            config_path,
            controller,
            font_normal,
            font_bold,
            lbl_run,
            lbl_win,
            lbl_screen,
            lbl_count,
            tab_mode,
            room_controls,
            radio_table_spec,
            combo_table,
            friend_controls,
            radio_friend_name,
            edit_friend_name,
            btn_scan_friends,
            combo_scanned_friends,
            chk_avoid_consecutive,
            edit_friend_refresh,
            chk_friend_backoff,
            edit_friend_backoff_cnt,
            edit_friend_backoff_mins,
            scanned_friends: Vec::new(),
            radio_play_cur,
            chk_auto_log,
            chk_auto_speed,
            chk_auto_reconnect,
            edit_freeze_secs,
            combo_reconnect_play,
            chk_wait_enter,
            chk_wait_pointer,
            chk_prevent_sleep,
            combo_click_mode,
            btn_toggle,
            edit_log,
            log_lines: Vec::new(),
            suppress_events: false,
        });
        if let Ok(mut guard) = cell.try_borrow_mut() {
            if let Some(ui) = guard.as_mut() {
                ui.update_tab_visibility();
                ui.update_enable_states(&config);
                ui.refresh_from_shared();
            }
        }
    });

    unsafe {
        ShowWindow(hwnd, SW_SHOW);
        UpdateWindow(hwnd);

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}
