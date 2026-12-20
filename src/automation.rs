use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::config::{AppConfig, AppMode, ClickMode, FriendSelectMode, TableMode};
use crate::detector::{
    detect_screen, ContentRect, DuelBoardSnapshot, Frame, FriendRow, FriendSignature,
    LogButtonState, ScreenState,
};
use crate::keyboard::{KeyboardMonitor, TypingWaitStatus};
use crate::ocr::{matches_friend_name, recognize_friend_names};
use crate::win32::{
    capture_window_bgra, find_masterduel_window, perform_focus_and_restore_click,
    perform_foreground_only_click, ClickResult, PostMessageW, HWND, WM_APP,
};

pub const WM_APP_UPDATE: u32 = WM_APP + 10;

#[derive(Clone, Debug, PartialEq)]
pub enum PlannedAction {
    None,
    ClickSpectateTable {
        table_index: u8,
        nx: f64,
        ny: f64,
    },
    ClickHomeFriendButton {
        nx: f64,
        ny: f64,
    },
    ClickFriendListClose {
        nx: f64,
        ny: f64,
    },
    ClickFriendRow {
        row_index: u8,
        label: String,
        nx: f64,
        ny: f64,
    },
    ClickFriendModalSpectate {
        nx: f64,
        ny: f64,
    },
    ClickFriendModalCancel {
        nx: f64,
        ny: f64,
    },
    ClickSpectateDialog {
        label: &'static str,
        nx: f64,
        ny: f64,
    },
    ClickOpenLog {
        nx: f64,
        ny: f64,
    },
    ClickSpeedButton {
        nx: f64,
        ny: f64,
    },
    ClickFinishedOk {
        nx: f64,
        ny: f64,
    },
    ClickNoticeOk {
        nx: f64,
        ny: f64,
    },
    ClickDuelGear {
        nx: f64,
        ny: f64,
    },
    ClickGameSettingsEnd {
        nx: f64,
        ny: f64,
    },
    ClickEndSpectateYes {
        nx: f64,
        ny: f64,
    },
    ClickServerErrorRetry {
        nx: f64,
        ny: f64,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReconnectPhase {
    None,
    OpeningSettings { retries: u32 },
    ConfirmingEnd,
    Rejoining { since: Instant },
}

/// Pure state machine (unit-testable without Win32 windows).
#[derive(Clone, Debug)]
pub struct StateMachine {
    last_kind: u8,
    stable_count: u32,
    pub log_opened_this_duel: bool,
    pub log_retry_count: u32,
    pub speed_clicked_this_duel: bool,
    pub speed_retry_count: u32,
    last_auto_speed_setting: bool,
    pub last_friend_row_clicked: Option<u8>,
    pub friend_list_wait_since: Option<Instant>,
    pub consecutive_empty_friend_refreshes: u32,
    pub friend_backoff_logged: bool,
    pub reconnect_phase: ReconnectPhase,
    pub last_room_table: Option<u8>,
    pub spectate_count: u64,
    next_allowed_at: Option<Instant>,
}

impl Default for StateMachine {
    fn default() -> Self {
        Self {
            last_kind: 255,
            stable_count: 0,
            log_opened_this_duel: false,
            log_retry_count: 0,
            speed_clicked_this_duel: false,
            speed_retry_count: 0,
            last_auto_speed_setting: false,
            last_friend_row_clicked: None,
            friend_list_wait_since: None,
            consecutive_empty_friend_refreshes: 0,
            friend_backoff_logged: false,
            reconnect_phase: ReconnectPhase::None,
            last_room_table: None,
            spectate_count: 0,
            next_allowed_at: None,
        }
    }
}

impl StateMachine {
    pub fn reset_stability(&mut self) {
        self.last_kind = 255;
        self.stable_count = 0;
        self.next_allowed_at = None;
    }

    pub fn set_cooldown(&mut self, now: Instant, ms: u64) {
        self.next_allowed_at = Some(now + Duration::from_millis(ms));
    }

    pub fn start_freeze_reconnect(&mut self) {
        self.reconnect_phase = ReconnectPhase::OpeningSettings { retries: 0 };
        self.next_allowed_at = None;
    }

    pub fn cancel_reconnect(&mut self) {
        self.reconnect_phase = ReconnectPhase::None;
    }

    pub fn is_rejoining(&self, now: Instant) -> bool {
        matches!(
            self.reconnect_phase,
            ReconnectPhase::Rejoining { since }
                if now.duration_since(since) < Duration::from_secs(35)
        )
    }

    pub fn current_friend_refresh_wait(&self, cfg: &AppConfig) -> (Duration, bool) {
        if cfg.friend_backoff_enabled
            && self.consecutive_empty_friend_refreshes >= cfg.friend_backoff_after_count
        {
            (Duration::from_secs(cfg.friend_backoff_mins * 60), true)
        } else {
            (Duration::from_secs(cfg.friend_refresh_secs), false)
        }
    }

    pub fn step_with_friend_pick(
        &mut self,
        state: &ScreenState,
        cfg: &AppConfig,
        now: Instant,
        picked_friend: Option<(u8, String, f64, f64)>,
    ) -> PlannedAction {
        // Expire stale Rejoining state after 35s
        if let ReconnectPhase::Rejoining { since } = self.reconnect_phase {
            if now.duration_since(since) >= Duration::from_secs(35) {
                self.reconnect_phase = ReconnectPhase::None;
            }
        }

        // Reset speed flag when user toggles auto_speed_up from OFF -> ON
        if cfg.auto_speed_up && !self.last_auto_speed_setting {
            self.speed_clicked_this_duel = false;
            self.speed_retry_count = 0;
        }
        self.last_auto_speed_setting = cfg.auto_speed_up;

        let kind = state.kind_id();
        if kind == self.last_kind {
            self.stable_count = self.stable_count.saturating_add(1);
        } else {
            self.last_kind = kind;
            self.stable_count = 1;
            if kind != 6 {
                self.friend_list_wait_since = None;
            }
        }

        // Transition reconnect phase when returning to Room / FriendList / Home after ending spectate
        if matches!(
            state,
            ScreenState::Room { .. } | ScreenState::FriendList { .. } | ScreenState::Home { .. }
        ) && matches!(self.reconnect_phase, ReconnectPhase::ConfirmingEnd)
        {
            self.reconnect_phase = ReconnectPhase::Rejoining { since: now };
        }

        if matches!(state, ScreenState::Finished) {
            self.reconnect_phase = ReconnectPhase::None;
        }

        if let ScreenState::InDuel {
            log_state,
            speed_active,
            ..
        } = state
        {
            if matches!(self.reconnect_phase, ReconnectPhase::Rejoining { .. }) {
                self.reconnect_phase = ReconnectPhase::None;
            }
            if *log_state == LogButtonState::Open {
                self.log_opened_this_duel = true;
            }
            if *speed_active {
                self.speed_clicked_this_duel = true;
            }
        }

        // Require 2 consecutive matching frames to avoid acting on transitions/flicker
        if self.stable_count < 2 {
            return PlannedAction::None;
        }

        if let Some(until) = self.next_allowed_at {
            if now < until {
                return PlannedAction::None;
            }
        }

        // Shared duel-lifecycle screens
        match state {
            ScreenState::GameSettings => {
                // CRITICAL SAFETY GUARD: never click 観戦終了 unless app initiated freeze reconnect.
                if matches!(self.reconnect_phase, ReconnectPhase::OpeningSettings { .. }) {
                    let (nx, ny) = ScreenState::game_settings_end_spectate_click();
                    return PlannedAction::ClickGameSettingsEnd { nx, ny };
                }
                return PlannedAction::None;
            }
            ScreenState::EndSpectateConfirm => {
                // CRITICAL SAFETY GUARD: never confirm はい unless app initiated freeze reconnect.
                if matches!(
                    self.reconnect_phase,
                    ReconnectPhase::OpeningSettings { .. } | ReconnectPhase::ConfirmingEnd
                ) {
                    let (nx, ny) = ScreenState::end_spectate_confirm_yes_click();
                    return PlannedAction::ClickEndSpectateYes { nx, ny };
                }
                return PlannedAction::None;
            }
            ScreenState::SpectateDialog => {
                let (mode, label) = if self.is_rejoining(now) {
                    let m = cfg.reconnect_playback_mode;
                    let lbl = match m {
                        crate::config::PlaybackMode::FromCurrent => "再接続: 現在のところから",
                        crate::config::PlaybackMode::FromStart => "再接続: はじめから",
                    };
                    (m, lbl)
                } else {
                    (cfg.playback_mode, cfg.playback_mode.label())
                };
                let (nx, ny) = ScreenState::spectate_dialog_click(mode);
                return PlannedAction::ClickSpectateDialog { label, nx, ny };
            }
            ScreenState::InDuel {
                log_state,
                speed_active,
                ..
            } => {
                if let ReconnectPhase::OpeningSettings { retries } = self.reconnect_phase {
                    if retries < 3 {
                        let (nx, ny) = ScreenState::duel_settings_gear_click();
                        return PlannedAction::ClickDuelGear { nx, ny };
                    } else {
                        self.reconnect_phase = ReconnectPhase::None;
                    }
                }
                if cfg.auto_open_log
                    && !self.log_opened_this_duel
                    && *log_state == LogButtonState::Closed
                    && self.log_retry_count < 6
                {
                    let (nx, ny) = ScreenState::log_button_click();
                    return PlannedAction::ClickOpenLog { nx, ny };
                }
                if cfg.auto_speed_up
                    && !self.speed_clicked_this_duel
                    && !*speed_active
                    && self.speed_retry_count < 3
                {
                    let (nx, ny) = ScreenState::speed_button_click();
                    return PlannedAction::ClickSpeedButton { nx, ny };
                }
                return PlannedAction::None;
            }
            ScreenState::NoticeOkDialog => {
                let (nx, ny) = ScreenState::notice_ok_click();
                return PlannedAction::ClickNoticeOk { nx, ny };
            }
            ScreenState::ServerErrorRetry => {
                let (nx, ny) = ScreenState::server_error_retry_click();
                return PlannedAction::ClickServerErrorRetry { nx, ny };
            }
            ScreenState::Finished => {
                let (nx, ny) = ScreenState::finished_ok_click();
                return PlannedAction::ClickFinishedOk { nx, ny };
            }
            _ => {}
        }

        // Mode-specific navigation screens
        match cfg.app_mode {
            AppMode::Room => match state {
                ScreenState::Room { tables } => {
                    let target = match cfg.table_mode {
                        TableMode::Auto => {
                            if self.is_rejoining(now) {
                                self.last_room_table
                                    .and_then(|last_idx| {
                                        tables
                                            .iter()
                                            .find(|t| t.index == last_idx && t.can_spectate)
                                    })
                                    .or_else(|| tables.iter().find(|t| t.can_spectate))
                            } else {
                                tables.iter().find(|t| t.can_spectate)
                            }
                        }
                        TableMode::Specific => tables
                            .iter()
                            .find(|t| t.index == cfg.target_table && t.can_spectate),
                    };
                    if let Some(t) = target {
                        PlannedAction::ClickSpectateTable {
                            table_index: t.index,
                            nx: t.click_nx,
                            ny: t.click_ny,
                        }
                    } else {
                        PlannedAction::None
                    }
                }
                _ => PlannedAction::None,
            },
            AppMode::Friend => match state {
                ScreenState::Home { .. } => {
                    let (nx, ny) = ScreenState::home_friend_button_click();
                    PlannedAction::ClickHomeFriendButton { nx, ny }
                }
                ScreenState::FriendList { .. } => {
                    if let Some((idx, label, nx, ny)) = picked_friend {
                        self.friend_list_wait_since = None;
                        self.consecutive_empty_friend_refreshes = 0;
                        self.friend_backoff_logged = false;
                        PlannedAction::ClickFriendRow {
                            row_index: idx,
                            label,
                            nx,
                            ny,
                        }
                    } else {
                        let (wait_dur, _) = self.current_friend_refresh_wait(cfg);
                        let start = *self.friend_list_wait_since.get_or_insert(now);
                        if now.duration_since(start) >= wait_dur {
                            self.friend_list_wait_since = None;
                            let (nx, ny) = ScreenState::friend_list_close_click();
                            PlannedAction::ClickFriendListClose { nx, ny }
                        } else {
                            PlannedAction::None
                        }
                    }
                }
                ScreenState::FriendModal { can_spectate } => {
                    if *can_spectate {
                        let (nx, ny) = ScreenState::friend_modal_spectate_click();
                        PlannedAction::ClickFriendModalSpectate { nx, ny }
                    } else {
                        let (nx, ny) = ScreenState::friend_modal_cancel_click();
                        PlannedAction::ClickFriendModalCancel { nx, ny }
                    }
                }
                _ => PlannedAction::None,
            },
        }
    }

    #[cfg(test)]
    pub fn step(&mut self, state: &ScreenState, cfg: &AppConfig, now: Instant) -> PlannedAction {
        self.step_with_friend_pick(state, cfg, now, None)
    }

    pub fn on_action_executed(&mut self, action: &PlannedAction, now: Instant) {
        match action {
            PlannedAction::ClickSpectateTable { table_index, .. } => {
                self.last_room_table = Some(*table_index);
                self.set_cooldown(now, 900);
            }
            PlannedAction::ClickHomeFriendButton { .. } => {
                self.set_cooldown(now, 1500);
            }
            PlannedAction::ClickFriendListClose { .. } => {
                self.last_friend_row_clicked = None;
                self.consecutive_empty_friend_refreshes =
                    self.consecutive_empty_friend_refreshes.saturating_add(1);
                self.set_cooldown(now, 1200);
            }
            PlannedAction::ClickFriendRow { row_index, .. } => {
                self.last_friend_row_clicked = Some(*row_index);
                self.consecutive_empty_friend_refreshes = 0;
                self.friend_backoff_logged = false;
                self.set_cooldown(now, 1200);
            }
            PlannedAction::ClickFriendModalSpectate { .. } => {
                self.last_friend_row_clicked = None;
                self.consecutive_empty_friend_refreshes = 0;
                self.friend_backoff_logged = false;
                self.set_cooldown(now, 1200);
            }
            PlannedAction::ClickFriendModalCancel { .. } => {
                self.set_cooldown(now, 1000);
            }
            PlannedAction::ClickSpectateDialog { .. } => {
                self.reconnect_phase = ReconnectPhase::None;
                self.consecutive_empty_friend_refreshes = 0;
                self.friend_backoff_logged = false;
                self.log_opened_this_duel = false;
                self.log_retry_count = 0;
                self.speed_clicked_this_duel = false;
                self.speed_retry_count = 0;
                self.set_cooldown(now, 2200);
            }
            PlannedAction::ClickOpenLog { .. } => {
                self.log_retry_count = self.log_retry_count.saturating_add(1);
                self.set_cooldown(now, 1500);
            }
            PlannedAction::ClickSpeedButton { .. } => {
                self.speed_retry_count = self.speed_retry_count.saturating_add(1);
                self.set_cooldown(now, 1200);
            }
            PlannedAction::ClickNoticeOk { .. } => {
                self.set_cooldown(now, 1000);
            }
            PlannedAction::ClickServerErrorRetry { .. } => {
                self.set_cooldown(now, 3000);
            }
            PlannedAction::ClickDuelGear { .. } => {
                if let ReconnectPhase::OpeningSettings { retries } = self.reconnect_phase {
                    self.reconnect_phase = ReconnectPhase::OpeningSettings {
                        retries: retries.saturating_add(1),
                    };
                }
                self.set_cooldown(now, 1800);
            }
            PlannedAction::ClickGameSettingsEnd { .. } => {
                self.reconnect_phase = ReconnectPhase::ConfirmingEnd;
                self.set_cooldown(now, 1200);
            }
            PlannedAction::ClickEndSpectateYes { .. } => {
                self.reconnect_phase = ReconnectPhase::Rejoining { since: now };
                self.log_opened_this_duel = false;
                self.log_retry_count = 0;
                self.speed_clicked_this_duel = false;
                self.speed_retry_count = 0;
                self.set_cooldown(now, 2000);
            }
            PlannedAction::ClickFinishedOk { .. } => {
                self.spectate_count = self.spectate_count.saturating_add(1);
                self.reconnect_phase = ReconnectPhase::None;
                self.consecutive_empty_friend_refreshes = 0;
                self.friend_backoff_logged = false;
                self.log_opened_this_duel = false;
                self.log_retry_count = 0;
                self.speed_clicked_this_duel = false;
                self.speed_retry_count = 0;
                self.last_friend_row_clicked = None;
                self.set_cooldown(now, 2000);
            }
            PlannedAction::None => {}
        }
    }
}

#[derive(Clone, Debug)]
pub struct UiSnapshot {
    pub running: bool,
    pub window_status: String,
    pub screen_status: String,
    pub spectate_count: u64,
    pub pending_logs: Vec<String>,
    pub scanned_friends_update: Option<Vec<String>>,
}

pub struct SharedState {
    pub config: AppConfig,
    pub window_status: String,
    pub screen_status: String,
    pub spectate_count: u64,
    logs: VecDeque<String>,
    scanned_friends_update: Option<Vec<String>>,
    notify_hwnd: usize,
}

impl SharedState {
    pub fn new(config: AppConfig) -> Self {
        Self {
            config,
            window_status: "未検出".to_string(),
            screen_status: "待機中".to_string(),
            spectate_count: 0,
            logs: VecDeque::new(),
            scanned_friends_update: None,
            notify_hwnd: 0,
        }
    }

    pub fn set_notify_hwnd(&mut self, hwnd: HWND) {
        self.notify_hwnd = hwnd as usize;
    }

    pub fn push_log(&mut self, msg: String) {
        let ts = format_local_time();
        self.logs.push_back(format!("[{}] {}", ts, msg));
        while self.logs.len() > 200 {
            self.logs.pop_front();
        }
        self.notify();
    }

    pub fn set_scanned_friends(&mut self, names: Vec<String>) {
        self.scanned_friends_update = Some(names);
        self.notify();
    }

    pub fn take_snapshot(&mut self, running: bool) -> UiSnapshot {
        let pending_logs: Vec<String> = self.logs.drain(..).collect();
        let scanned_friends_update = self.scanned_friends_update.take();
        UiSnapshot {
            running,
            window_status: self.window_status.clone(),
            screen_status: self.screen_status.clone(),
            spectate_count: self.spectate_count,
            pending_logs,
            scanned_friends_update,
        }
    }

    fn notify(&self) {
        if self.notify_hwnd != 0 {
            unsafe {
                let _ = PostMessageW(self.notify_hwnd as HWND, WM_APP_UPDATE, 0, 0);
            }
        }
    }
}

pub struct AutomationController {
    pub shared: Arc<Mutex<SharedState>>,
    running: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}

impl AutomationController {
    pub fn new(config: AppConfig) -> Self {
        Self {
            shared: Arc::new(Mutex::new(SharedState::new(config))),
            running: Arc::new(AtomicBool::new(false)),
            worker: None,
        }
    }

    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::SeqCst)
    }

    pub fn start(&mut self) {
        if self.is_running() {
            return;
        }
        self.running.store(true, Ordering::SeqCst);
        if let Ok(mut s) = self.shared.lock() {
            let mode_name = match s.config.app_mode {
                AppMode::Room => "ルームマッチ観戦",
                AppMode::Friend => "フレンド観戦",
            };
            s.push_log(format!("{} を開始しました。", mode_name));
        }
        let shared = Arc::clone(&self.shared);
        let running = Arc::clone(&self.running);
        self.worker = Some(thread::spawn(move || {
            worker_loop(shared, running);
        }));
    }

    pub fn stop(&mut self, reason: &str) {
        let was_running = self.running.swap(false, Ordering::SeqCst);
        if let Some(handle) = self.worker.take() {
            let _ = handle.join();
        }
        if was_running {
            if let Ok(mut s) = self.shared.lock() {
                s.screen_status = "停止中".to_string();
                s.push_log(reason.to_string());
            }
        }
    }

    pub fn diagnose_now(&self) {
        let shared = Arc::clone(&self.shared);
        thread::spawn(move || {
            run_diagnosis(shared);
        });
    }

    pub fn scan_friends_now(&self) {
        let shared = Arc::clone(&self.shared);
        thread::spawn(move || {
            run_friend_scan(shared);
        });
    }
}

impl Drop for AutomationController {
    fn drop(&mut self) {
        self.running.store(false, Ordering::SeqCst);
        if let Some(handle) = self.worker.take() {
            let _ = handle.join();
        }
    }
}

struct OcrCache {
    at: Instant,
    row_ranges: Vec<(f64, f64)>,
    names: Vec<String>,
}

fn select_friend_candidate(
    frame: &Frame,
    rect: &ContentRect,
    rows: &[FriendRow],
    cfg: &AppConfig,
    avoid_row: Option<u8>,
    avoid_sig: Option<&FriendSignature>,
    avoid_name: Option<&str>,
    cache: &mut Option<OcrCache>,
    shared: &Arc<Mutex<SharedState>>,
) -> Option<(u8, String, f64, f64, FriendSignature, Option<String>)> {
    let dueling: Vec<&FriendRow> = rows.iter().filter(|r| r.in_duel).collect();
    if dueling.is_empty() {
        return None;
    }

    let is_last_player = |row: &FriendRow, ocr_name: Option<&str>| -> bool {
        if !cfg.avoid_consecutive_friend {
            return false;
        }
        if let Some(prev_sig) = avoid_sig {
            if row.signature.is_same_player(prev_sig) {
                return true;
            }
        }
        if let (Some(prev_nm), Some(cur_nm)) = (avoid_name, ocr_name) {
            if !prev_nm.is_empty() && matches_friend_name(cur_nm, prev_nm) {
                return true;
            }
        }
        avoid_sig.is_none() && avoid_name.is_none() && Some(row.index) == avoid_row
    };

    match cfg.friend_select_mode {
        FriendSelectMode::Random => {
            let filtered: Vec<&FriendRow> = dueling
                .iter()
                .copied()
                .filter(|r| !is_last_player(r, None))
                .collect();
            let pool = if filtered.is_empty() { &dueling } else { &filtered };
            let seed = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.subsec_nanos() as usize)
                .unwrap_or(0);
            let pick = pool[seed % pool.len()];
            Some((
                pick.index,
                format!("ランダム: 行{}", pick.index),
                pick.click_nx,
                pick.click_ny,
                pick.signature.clone(),
                None,
            ))
        }
        FriendSelectMode::ByName => {
            if cfg.target_friend_name.trim().is_empty() {
                return None;
            }
            let ranges: Vec<(f64, f64)> = dueling.iter().map(|r| (r.y0, r.y1)).collect();
            let now = Instant::now();
            let reuse = cache.as_ref().is_some_and(|c| {
                now.duration_since(c.at) < Duration::from_secs(3) && c.row_ranges == ranges
            });
            let names = if reuse {
                cache.as_ref().unwrap().names.clone()
            } else {
                match recognize_friend_names(frame, rect, &ranges) {
                    Ok(res) => {
                        *cache = Some(OcrCache {
                            at: now,
                            row_ranges: ranges,
                            names: res.clone(),
                        });
                        res
                    }
                    Err(err) => {
                        if let Ok(mut s) = shared.lock() {
                            s.push_log(format!("OCR読取エラー: {}", err));
                        }
                        return None;
                    }
                }
            };

            let matched: Vec<(&FriendRow, &String)> = dueling
                .iter()
                .copied()
                .zip(names.iter())
                .filter(|(_, name)| matches_friend_name(name, &cfg.target_friend_name))
                .collect();
            if matched.is_empty() {
                return None;
            }
            let chosen = matched
                .iter()
                .copied()
                .find(|(row, name)| !is_last_player(row, Some(name.as_str())))
                .unwrap_or(matched[0]);
            Some((
                chosen.0.index,
                chosen.1.clone(),
                chosen.0.click_nx,
                chosen.0.click_ny,
                chosen.0.signature.clone(),
                Some(chosen.1.clone()),
            ))
        }
    }
}

fn worker_loop(shared: Arc<Mutex<SharedState>>, running: Arc<AtomicBool>) {
    let mut sm = StateMachine::default();
    let mut last_win_status = String::new();
    let mut last_screen_status = String::new();
    let mut ocr_cache: Option<OcrCache> = None;
    let mut last_friend_sig: Option<FriendSignature> = None;
    let mut last_friend_ocr_name: Option<String> = None;
    let kb_monitor = KeyboardMonitor::start();
    let mut waiting_for_enter_logged = false;
    let mut waiting_for_pointer_logged = false;
    let mut duel_baseline: Option<DuelBoardSnapshot> = None;
    let mut last_duel_progress_at: Option<Instant> = None;
    let mut unknown_since: Option<Instant> = None;
    let mut last_auto_reconnect_setting = false;

    while running.load(Ordering::SeqCst) {
        let cfg = match shared.lock() {
            Ok(s) => s.config.clone(),
            Err(_) => break,
        };

        let Some(win) = find_masterduel_window() else {
            let ws = "未検出（masterduel を起動してください）".to_string();
            if ws != last_win_status {
                last_win_status = ws.clone();
                if let Ok(mut s) = shared.lock() {
                    s.window_status = ws;
                    s.screen_status = "待機中".to_string();
                    s.notify();
                }
            }
            sm.reset_stability();
            sleep_interruptible(&running, cfg.poll_interval_ms.max(400));
            continue;
        };

        if win.is_iconic {
            let ws = "最小化中（裏監視できません・復元してください）".to_string();
            if ws != last_win_status {
                last_win_status = ws.clone();
                if let Ok(mut s) = shared.lock() {
                    s.window_status = ws;
                    s.screen_status = "最小化で停止中".to_string();
                    s.push_log("マスターデュエルが最小化されています。最小化を解除して他ウィンドウの後ろに置いてください。".to_string());
                }
            }
            sm.reset_stability();
            sleep_interruptible(&running, 500);
            continue;
        }

        let pos_label = if win.is_foreground {
            "前面"
        } else {
            "裏画面"
        };
        let ws = format!("接続中 {}x{} ({})", win.client_w, win.client_h, pos_label);

        let Some(cap) = capture_window_bgra(win.hwnd) else {
            let ws_err = "キャプチャ失敗（PrintWindow）".to_string();
            if ws_err != last_win_status {
                last_win_status = ws_err.clone();
                if let Ok(mut s) = shared.lock() {
                    s.window_status = ws_err;
                    s.notify();
                }
            }
            sleep_interruptible(&running, 500);
            continue;
        };

        let det = detect_screen(&cap.frame);
        let screen_label = match &det.state {
            ScreenState::Room { tables } => {
                let open_nums: Vec<String> = tables
                    .iter()
                    .filter(|t| t.can_spectate)
                    .map(|t| t.index.to_string())
                    .collect();
                if open_nums.is_empty() {
                    "ルームマッチ画面（観戦可能卓なし）".to_string()
                } else {
                    format!("ルームマッチ画面（観戦可: TABLE {}）", open_nums.join(", "))
                }
            }
            ScreenState::FriendList { rows } => {
                let cnt = rows.iter().filter(|r| r.in_duel).count();
                let (_, is_extended) = sm.current_friend_refresh_wait(&cfg);
                if cfg.app_mode == AppMode::Friend && is_extended {
                    format!(
                        "フレンド一覧（表示{}人 / 対戦中{}人・延長待機{}分）",
                        rows.len(),
                        cnt,
                        cfg.friend_backoff_mins
                    )
                } else {
                    format!("フレンド一覧（表示{}人 / 対戦中{}人）", rows.len(), cnt)
                }
            }
            other => other.short_label().to_string(),
        };

        if ws != last_win_status || screen_label != last_screen_status {
            last_win_status = ws.clone();
            last_screen_status = screen_label.clone();
            if let Ok(mut s) = shared.lock() {
                s.window_status = ws;
                s.screen_status = screen_label;
                s.notify();
            }
        }

        let now = Instant::now();

        // Freeze detection tracker (resets outside InDuel, when disabled, or during sustained Unknown cutscenes)
        if !cfg.auto_reconnect_freeze {
            duel_baseline = None;
            last_duel_progress_at = None;
            unknown_since = None;
            if matches!(
                sm.reconnect_phase,
                ReconnectPhase::OpeningSettings { .. } | ReconnectPhase::ConfirmingEnd
            ) {
                sm.cancel_reconnect();
            }
        } else {
            if !last_auto_reconnect_setting {
                duel_baseline = None;
                last_duel_progress_at = None;
            }
            match &det.state {
                ScreenState::InDuel { log_state, .. } => {
                    unknown_since = None;
                    let snap = DuelBoardSnapshot::capture(
                        &cap.frame,
                        &det.rect,
                        *log_state == LogButtonState::Open,
                    );
                    if let (Some(prev), Some(last_at)) = (&duel_baseline, last_duel_progress_at) {
                        if prev.has_significant_change(&snap) {
                            duel_baseline = Some(snap);
                            last_duel_progress_at = Some(now);
                            if matches!(sm.reconnect_phase, ReconnectPhase::OpeningSettings { .. })
                            {
                                sm.cancel_reconnect();
                                if let Ok(mut s) = shared.lock() {
                                    s.push_log(
                                        "試合の動きを再検出したため再接続をキャンセルしました。"
                                            .to_string(),
                                    );
                                }
                            }
                        } else if matches!(sm.reconnect_phase, ReconnectPhase::None)
                            && now.duration_since(last_at)
                                >= Duration::from_secs(cfg.freeze_timeout_secs)
                        {
                            sm.start_freeze_reconnect();
                            last_duel_progress_at = Some(now);
                            if let Ok(mut s) = shared.lock() {
                                s.push_log(format!(
                                    "試合が{}秒間停止しているため再接続を試みます（再接続先: {}）...",
                                    cfg.freeze_timeout_secs,
                                    cfg.reconnect_playback_mode.label()
                                ));
                            }
                        }
                    } else {
                        duel_baseline = Some(snap);
                        last_duel_progress_at = Some(now);
                    }
                }
                ScreenState::Unknown => {
                    let started = *unknown_since.get_or_insert(now);
                    if now.duration_since(started) >= Duration::from_millis(1500) {
                        duel_baseline = None;
                        last_duel_progress_at = None;
                    }
                }
                ScreenState::Room { .. }
                | ScreenState::FriendList { .. }
                | ScreenState::Home { .. }
                | ScreenState::SpectateDialog
                | ScreenState::Finished
                | ScreenState::GameSettings
                | ScreenState::EndSpectateConfirm
                | ScreenState::ServerErrorRetry => {
                    unknown_since = None;
                    duel_baseline = None;
                    last_duel_progress_at = None;
                }
                _ => {
                    unknown_since = None;
                }
            }
        }
        last_auto_reconnect_setting = cfg.auto_reconnect_freeze;

        let picked_full = if cfg.app_mode == AppMode::Friend {
            if let ScreenState::FriendList { rows } = &det.state {
                // Only run OCR after stability >= 1 so we don't spam during transitions
                if sm.stable_count >= 1 {
                    let (avoid_row, avoid_sig, avoid_name) = if sm.is_rejoining(now) {
                        (None, None, None)
                    } else {
                        (
                            sm.last_friend_row_clicked,
                            last_friend_sig.as_ref(),
                            last_friend_ocr_name.as_deref(),
                        )
                    };
                    select_friend_candidate(
                        &cap.frame,
                        &det.rect,
                        rows,
                        &cfg,
                        avoid_row,
                        avoid_sig,
                        avoid_name,
                        &mut ocr_cache,
                        &shared,
                    )
                } else {
                    None
                }
            } else {
                None
            }
        } else {
            None
        };

        let picked_sig_and_name = picked_full
            .as_ref()
            .map(|(_, _, _, _, sig, nm)| (sig.clone(), nm.clone()));
        let picked_friend = picked_full.map(|(i, l, x, y, _, _)| (i, l, x, y));

        if cfg.app_mode == AppMode::Friend
            && matches!(det.state, ScreenState::FriendList { .. })
            && picked_friend.is_none()
        {
            let (_, is_extended) = sm.current_friend_refresh_wait(&cfg);
            if is_extended && !sm.friend_backoff_logged {
                sm.friend_backoff_logged = true;
                if let Ok(mut s) = shared.lock() {
                    s.push_log(format!(
                        "対戦中のフレンドが見つからない状態が{}回続いたため、再読み込み間隔を{}分に延長して待機します。",
                        sm.consecutive_empty_friend_refreshes, cfg.friend_backoff_mins
                    ));
                }
            } else if !is_extended {
                sm.friend_backoff_logged = false;
            }
        }

        let action = sm.step_with_friend_pick(&det.state, &cfg, now, picked_friend);

        if action != PlannedAction::None {
            let (desc, nx, ny) = match &action {
                PlannedAction::ClickSpectateTable {
                    table_index,
                    nx,
                    ny,
                } => (format!("TABLE {} の「観戦」", table_index), *nx, *ny),
                PlannedAction::ClickHomeFriendButton { nx, ny } => {
                    ("ホームの「フレンド」ボタン".to_string(), *nx, *ny)
                }
                PlannedAction::ClickFriendListClose { nx, ny } => {
                    ("フレンド一覧を閉じて更新".to_string(), *nx, *ny)
                }
                PlannedAction::ClickFriendRow { label, nx, ny, .. } => {
                    (format!("フレンド「{}」", label), *nx, *ny)
                }
                PlannedAction::ClickFriendModalSpectate { nx, ny } => {
                    ("フレンド「デュエル観戦」".to_string(), *nx, *ny)
                }
                PlannedAction::ClickFriendModalCancel { nx, ny } => {
                    ("フレンドメニュー「キャンセル」".to_string(), *nx, *ny)
                }
                PlannedAction::ClickSpectateDialog { label, nx, ny } => {
                    (format!("観戦開始「{}」", label), *nx, *ny)
                }
                PlannedAction::ClickOpenLog { nx, ny } => ("右下のログボタン".to_string(), *nx, *ny),
                PlannedAction::ClickSpeedButton { nx, ny } => {
                    ("倍速ボタン (>>)".to_string(), *nx, *ny)
                }
                PlannedAction::ClickFinishedOk { nx, ny } => {
                    ("終了画面の「OK」".to_string(), *nx, *ny)
                }
                PlannedAction::ClickNoticeOk { nx, ny } => {
                    ("通知ダイアログの「OK」".to_string(), *nx, *ny)
                }
                PlannedAction::ClickDuelGear { nx, ny } => {
                    ("左上の歯車ボタン（ゲーム設定）".to_string(), *nx, *ny)
                }
                PlannedAction::ClickGameSettingsEnd { nx, ny } => {
                    ("ゲーム設定の「観戦終了」".to_string(), *nx, *ny)
                }
                PlannedAction::ClickEndSpectateYes { nx, ny } => {
                    ("観戦終了確認の「はい」".to_string(), *nx, *ny)
                }
                PlannedAction::ClickServerErrorRetry { nx, ny } => {
                    ("サーバーエラーの「リトライ」".to_string(), *nx, *ny)
                }
                PlannedAction::None => unreachable!(),
            };

            let (cx, cy) = det.rect.to_client(nx, ny);
            let sx = cap.origin_x + cx;
            let sy = cap.origin_y + cy;

            if cfg.click_mode == ClickMode::ForegroundOnly && !win.is_foreground {
                sleep_interruptible(&running, cfg.poll_interval_ms);
                continue;
            }

            if cfg.wait_enter_while_typing && !win.is_foreground {
                match kb_monitor.check_status() {
                    TypingWaitStatus::WaitingForEnter | TypingWaitStatus::SettlingAfterEnter => {
                        if !waiting_for_enter_logged {
                            waiting_for_enter_logged = true;
                            if let Ok(mut s) = shared.lock() {
                                s.push_log("キーボード入力中のため、Enter 押下を確認するまで操作を待機します...".to_string());
                            }
                        }
                        sleep_interruptible(&running, 100);
                        continue;
                    }
                    TypingWaitStatus::Ready => {
                        if waiting_for_enter_logged {
                            waiting_for_enter_logged = false;
                            if let Ok(mut s) = shared.lock() {
                                s.push_log("Enter 確定（または入力終了）を確認したため操作を再開します。".to_string());
                            }
                        }
                    }
                }
            } else {
                waiting_for_enter_logged = false;
            }

            if cfg.wait_idle_while_pointing && !win.is_foreground {
                if kb_monitor.check_pointer_busy() {
                    if !waiting_for_pointer_logged {
                        waiting_for_pointer_logged = true;
                        if let Ok(mut s) = shared.lock() {
                            s.push_log("ペンタブ・マウス操作中のため、手を離すまで操作を待機します...".to_string());
                        }
                    }
                    sleep_interruptible(&running, 100);
                    continue;
                } else if waiting_for_pointer_logged {
                    waiting_for_pointer_logged = false;
                    if let Ok(mut s) = shared.lock() {
                        s.push_log("ペンタブ・マウスから手が離れたため操作を再開します。".to_string());
                    }
                }
            } else {
                waiting_for_pointer_logged = false;
            }

            let action_for_verify = action.clone();
            let verify_fn = move |fresh: &Frame| -> bool {
                let d = detect_screen(fresh);
                is_action_still_valid(&action_for_verify, &d.state)
            };

            kb_monitor.mark_self_action();
            let click_res = match cfg.click_mode {
                ClickMode::FocusAndRestore => {
                    perform_focus_and_restore_click(win.hwnd, sx, sy, verify_fn)
                }
                ClickMode::ForegroundOnly => {
                    perform_foreground_only_click(win.hwnd, sx, sy, verify_fn)
                }
            };
            kb_monitor.mark_self_action();

            match click_res {
                ClickResult::Clicked => {
                    if matches!(action, PlannedAction::ClickFriendRow { .. }) {
                        if let Some((sig, nm)) = picked_sig_and_name.clone() {
                            last_friend_sig = Some(sig);
                            last_friend_ocr_name = nm;
                        }
                    }
                    sleep_interruptible(&running, 320);
                    let transitioned = capture_window_bgra(win.hwnd)
                        .map(|after| did_action_succeed(&action, &detect_screen(&after.frame).state))
                        .unwrap_or(false);
                    if matches!(
                        action,
                        PlannedAction::ClickOpenLog { .. }
                            | PlannedAction::ClickSpeedButton { .. }
                            | PlannedAction::ClickSpectateDialog { .. }
                            | PlannedAction::ClickFinishedOk { .. }
                            | PlannedAction::ClickEndSpectateYes { .. }
                    ) {
                        duel_baseline = None;
                        last_duel_progress_at = None;
                    }
                    sm.on_action_executed(&action, Instant::now());
                    if let Ok(mut s) = shared.lock() {
                        s.spectate_count = sm.spectate_count;
                        let note = if transitioned {
                            "クリック成功・遷移確認"
                        } else {
                            "クリック実行・遷移待機中"
                        };
                        s.push_log(format!("{} をクリック ({})", desc, note));
                    }
                }
                ClickResult::AbortedPointerBusy => {
                    sm.set_cooldown(Instant::now(), 500);
                    if let Ok(mut s) = shared.lock() {
                        s.push_log(format!(
                            "{} はペンタブ・マウス操作を検知したため中止（手を離すと再実行します）",
                            desc
                        ));
                    }
                }
                ClickResult::AbortedPreCheckFailed => {
                    sm.reset_stability();
                    if let Ok(mut s) = shared.lock() {
                        s.push_log(format!(
                            "{} は直前で画面状態が変化したため誤操作防止で中止しました。",
                            desc
                        ));
                    }
                }
                ClickResult::AbortedFocusFailed => {
                    sm.set_cooldown(Instant::now(), 800);
                    if let Ok(mut s) = shared.lock() {
                        s.push_log(format!("{} のクリックを中止（前面フォーカス取得失敗）", desc));
                    }
                }
                ClickResult::AbortedNotVisible => {
                    sm.set_cooldown(Instant::now(), 800);
                    if let Ok(mut s) = shared.lock() {
                        s.push_log(format!(
                            "{} のクリックを中止（対象座標が他ウィンドウで隠れています）",
                            desc
                        ));
                    }
                }
                ClickResult::AbortedCursorFailed => {
                    sm.set_cooldown(Instant::now(), 600);
                    if let Ok(mut s) = shared.lock() {
                        s.push_log(format!(
                            "{} はカーソルが引き戻されたため中止（ペンタブから手を離すと再実行します）",
                            desc
                        ));
                    }
                }
            }
        }

        sleep_interruptible(&running, cfg.poll_interval_ms);
    }
}

fn is_action_still_valid(action: &PlannedAction, state: &ScreenState) -> bool {
    match action {
        PlannedAction::ClickSpectateTable { table_index, .. } => match state {
            ScreenState::Room { tables } => tables
                .iter()
                .any(|t| t.index == *table_index && t.can_spectate),
            _ => false,
        },
        PlannedAction::ClickHomeFriendButton { .. } => matches!(state, ScreenState::Home { .. }),
        PlannedAction::ClickFriendListClose { .. } => {
            matches!(state, ScreenState::FriendList { .. })
        }
        PlannedAction::ClickFriendRow { row_index, .. } => match state {
            ScreenState::FriendList { rows } => rows
                .iter()
                .any(|r| r.index == *row_index && r.in_duel),
            _ => false,
        },
        PlannedAction::ClickFriendModalSpectate { .. } => {
            matches!(state, ScreenState::FriendModal { can_spectate: true })
        }
        PlannedAction::ClickFriendModalCancel { .. } => {
            matches!(state, ScreenState::FriendModal { .. })
        }
        PlannedAction::ClickSpectateDialog { .. } => {
            matches!(state, ScreenState::SpectateDialog)
        }
        PlannedAction::ClickOpenLog { .. } => matches!(
            state,
            ScreenState::InDuel {
                log_state: LogButtonState::Closed,
                ..
            }
        ),
        PlannedAction::ClickSpeedButton { .. } => matches!(
            state,
            ScreenState::InDuel {
                speed_active: false,
                ..
            }
        ),
        PlannedAction::ClickFinishedOk { .. } => matches!(state, ScreenState::Finished),
        PlannedAction::ClickNoticeOk { .. } => matches!(state, ScreenState::NoticeOkDialog),
        PlannedAction::ClickDuelGear { .. } => matches!(state, ScreenState::InDuel { .. }),
        PlannedAction::ClickGameSettingsEnd { .. } => matches!(state, ScreenState::GameSettings),
        PlannedAction::ClickEndSpectateYes { .. } => {
            matches!(state, ScreenState::EndSpectateConfirm)
        }
        PlannedAction::ClickServerErrorRetry { .. } => {
            matches!(state, ScreenState::ServerErrorRetry)
        }
        PlannedAction::None => false,
    }
}

fn did_action_succeed(action: &PlannedAction, after: &ScreenState) -> bool {
    match action {
        PlannedAction::ClickSpectateTable { .. } => !matches!(after, ScreenState::Room { .. }),
        PlannedAction::ClickHomeFriendButton { .. } => !matches!(after, ScreenState::Home { .. }),
        PlannedAction::ClickFriendListClose { .. } => {
            !matches!(after, ScreenState::FriendList { .. })
        }
        PlannedAction::ClickFriendRow { .. } => !matches!(after, ScreenState::FriendList { .. }),
        PlannedAction::ClickFriendModalSpectate { .. }
        | PlannedAction::ClickFriendModalCancel { .. } => {
            !matches!(after, ScreenState::FriendModal { .. })
        }
        PlannedAction::ClickSpectateDialog { .. } => {
            !matches!(after, ScreenState::SpectateDialog)
        }
        PlannedAction::ClickOpenLog { .. } => matches!(
            after,
            ScreenState::InDuel {
                log_state: LogButtonState::Open,
                ..
            }
        ),
        PlannedAction::ClickSpeedButton { .. } => matches!(
            after,
            ScreenState::InDuel {
                speed_active: true,
                ..
            }
        ),
        PlannedAction::ClickFinishedOk { .. } => !matches!(after, ScreenState::Finished),
        PlannedAction::ClickNoticeOk { .. } => !matches!(after, ScreenState::NoticeOkDialog),
        PlannedAction::ClickDuelGear { .. } => matches!(after, ScreenState::GameSettings),
        PlannedAction::ClickGameSettingsEnd { .. } => {
            matches!(after, ScreenState::EndSpectateConfirm)
        }
        PlannedAction::ClickEndSpectateYes { .. } => {
            !matches!(after, ScreenState::EndSpectateConfirm)
        }
        PlannedAction::ClickServerErrorRetry { .. } => {
            !matches!(after, ScreenState::ServerErrorRetry)
        }
        PlannedAction::None => true,
    }
}

fn sleep_interruptible(running: &Arc<AtomicBool>, total_ms: u64) {
    let mut elapsed = 0u64;
    while elapsed < total_ms && running.load(Ordering::SeqCst) {
        let step = (total_ms - elapsed).min(50);
        thread::sleep(Duration::from_millis(step));
        elapsed += step;
    }
}

fn run_friend_scan(shared: Arc<Mutex<SharedState>>) {
    let Some(win) = find_masterduel_window() else {
        if let Ok(mut s) = shared.lock() {
            s.push_log("【フレンド読取】masterduel が見つかりません。".to_string());
        }
        return;
    };
    if win.is_iconic {
        if let Ok(mut s) = shared.lock() {
            s.push_log("【フレンド読取】最小化を解除してからお試しください。".to_string());
        }
        return;
    }
    let Some(cap) = capture_window_bgra(win.hwnd) else {
        if let Ok(mut s) = shared.lock() {
            s.push_log("【フレンド読取】PrintWindow キャプチャに失敗しました。".to_string());
        }
        return;
    };

    let det = detect_screen(&cap.frame);
    let rows = match det.state {
        ScreenState::FriendList { rows } => rows,
        other => {
            if let Ok(mut s) = shared.lock() {
                s.push_log(format!(
                    "【フレンド読取】フレンド一覧画面で実行してください（現在: {}）",
                    other.short_label()
                ));
            }
            return;
        }
    };
    if rows.is_empty() {
        if let Ok(mut s) = shared.lock() {
            s.push_log("【フレンド読取】表示中のフレンドが見つかりませんでした。".to_string());
        }
        return;
    }

    if let Ok(mut s) = shared.lock() {
        s.push_log(format!("【フレンド読取】{}人の名前をOCRで読み取り中...", rows.len()));
    }
    let ranges: Vec<(f64, f64)> = rows.iter().map(|r| (r.y0, r.y1)).collect();
    match recognize_friend_names(&cap.frame, &det.rect, &ranges) {
        Ok(names) => {
            let mut list = Vec::new();
            let mut log_lines = Vec::new();
            for (row, name) in rows.iter().zip(names.iter()) {
                let duel_tag = if row.in_duel { "対戦中" } else { "待機" };
                let disp = if name.is_empty() {
                    "(読取不可)".to_string()
                } else {
                    name.clone()
                };
                log_lines.push(format!("【フレンド読取】  行{}: {} [{}]", row.index, disp, duel_tag));
                if !name.is_empty() && !list.contains(name) {
                    list.push(name.clone());
                }
            }
            if let Ok(mut s) = shared.lock() {
                for line in log_lines {
                    s.push_log(line);
                }
                s.set_scanned_friends(list);
            }
        }
        Err(err) => {
            if let Ok(mut s) = shared.lock() {
                s.push_log(format!("【フレンド読取】失敗: {}", err));
            }
        }
    }
}

fn run_diagnosis(shared: Arc<Mutex<SharedState>>) {
    let Some(win) = find_masterduel_window() else {
        if let Ok(mut s) = shared.lock() {
            s.window_status = "未検出".to_string();
            s.push_log("【診断】masterduel のウィンドウが見つかりませんでした。".to_string());
        }
        return;
    };

    if win.is_iconic {
        if let Ok(mut s) = shared.lock() {
            s.window_status = "最小化中".to_string();
            s.push_log("【診断】ウィンドウが最小化されています。最小化を解除してから診断してください。".to_string());
        }
        return;
    }

    let Some(cap) = capture_window_bgra(win.hwnd) else {
        if let Ok(mut s) = shared.lock() {
            s.push_log("【診断】PrintWindow キャプチャに失敗しました。".to_string());
        }
        return;
    };

    let det = detect_screen(&cap.frame);
    let mut lines = Vec::new();
    let pos = if win.is_foreground {
        "前面"
    } else {
        "裏画面"
    };
    lines.push(format!(
        "【診断】ウィンドウ {}x{} ({}) / 有効領域 {:.0}x{:.0} (offset {:.0},{:.0})",
        win.client_w, win.client_h, pos, det.rect.w, det.rect.h, det.rect.x, det.rect.y
    ));
    lines.push(format!("【診断】判定結果: {}", det.state.short_label()));

    match &det.state {
        ScreenState::Room { tables } => {
            if tables.is_empty() {
                lines.push("【診断】  テーブル帯が検出されませんでした。".to_string());
            } else {
                for t in tables {
                    lines.push(format!(
                        "【診断】  TABLE {}: 観戦={} (icon_std L={:.1}/R={:.1}, bright L={:.2}/R={:.2}, 幅={:.3}, 黄中央={:.2}, 外L={:.2}/R={:.2}, NCC={:.2})",
                        t.index,
                        if t.can_spectate { "可" } else { "不可" },
                        t.left_icon_std,
                        t.right_icon_std,
                        t.left_icon_bright,
                        t.right_icon_bright,
                        t.text_x_span,
                        t.center_yellow,
                        t.flank_l_yellow,
                        t.flank_r_yellow,
                        t.ncc_kansen
                    ));
                }
            }
        }
        ScreenState::FriendList { rows } => {
            let duel_cnt = rows.iter().filter(|r| r.in_duel).count();
            lines.push(format!(
                "【診断】  表示フレンド: {}人 / 対戦中(金剣): {}人",
                rows.len(),
                duel_cnt
            ));
            for r in rows {
                lines.push(format!(
                    "【診断】  行{}: 対戦={} (gold_sword={:.3}, cy={:.3})",
                    r.index,
                    if r.in_duel { "可" } else { "不可" },
                    r.gold_sword,
                    r.click_ny
                ));
            }
        }
        ScreenState::InDuel {
            log_state,
            ncc_closed,
            ncc_open,
            speed_active,
        } => {
            lines.push(format!(
                "【診断】  ログボタン: {:?} (閉NCC={:.2}, 開NCC={:.2}) / 倍速状態: {}",
                log_state,
                ncc_closed,
                ncc_open,
                if *speed_active { "倍速ON" } else { "通常" }
            ));
        }
        _ => {}
    }

    if let Ok(mut s) = shared.lock() {
        s.window_status = format!("接続中 {}x{} ({})", win.client_w, win.client_h, pos);
        s.screen_status = det.state.short_label().to_string();
        for line in lines {
            s.push_log(line);
        }
    }
}

fn format_local_time() -> String {
    #[repr(C)]
    struct SYSTEMTIME {
        year: u16,
        month: u16,
        day_of_week: u16,
        day: u16,
        hour: u16,
        minute: u16,
        second: u16,
        milliseconds: u16,
    }
    extern "system" {
        fn GetLocalTime(lpSystemTime: *mut SYSTEMTIME);
    }
    let mut st = SYSTEMTIME {
        year: 0,
        month: 0,
        day_of_week: 0,
        day: 0,
        hour: 0,
        minute: 0,
        second: 0,
        milliseconds: 0,
    };
    unsafe {
        GetLocalTime(&mut st);
    }
    format!("{:02}:{:02}:{:02}", st.hour, st.minute, st.second)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::PlaybackMode;
    use crate::detector::TableStatus;

    fn sample_room(spectatable: &[u8]) -> ScreenState {
        let mut tables = Vec::new();
        for i in 1..=4u8 {
            tables.push(TableStatus {
                index: i,
                can_spectate: spectatable.contains(&i),
                click_nx: 0.33,
                click_ny: 0.24 * i as f64,
                left_icon_std: 50.0,
                right_icon_std: 50.0,
                left_icon_bright: 0.5,
                right_icon_bright: 0.5,
                text_x_span: 0.030,
                center_yellow: 0.4,
                flank_l_yellow: 0.0,
                flank_r_yellow: 0.0,
                ncc_kansen: 0.9,
            });
        }
        ScreenState::Room { tables }
    }

    #[test]
    fn full_lifecycle_and_table_modes() {
        let mut sm = StateMachine::default();
        let mut cfg = AppConfig::default();
        cfg.auto_speed_up = true;
        let t0 = Instant::now();

        // Room mode ignores Home / FriendList
        assert_eq!(sm.step(&ScreenState::Home { friend_dueling: true }, &cfg, t0), PlannedAction::None);
        assert_eq!(sm.step(&ScreenState::Home { friend_dueling: true }, &cfg, t0), PlannedAction::None);

        // 1. Room requires 2 consecutive frames
        let room = sample_room(&[2, 3]);
        assert_eq!(sm.step(&room, &cfg, t0), PlannedAction::None);
        let a = sm.step(&room, &cfg, t0);
        assert!(matches!(
            a,
            PlannedAction::ClickSpectateTable { table_index: 2, .. }
        ));

        // Specific table 1 -> should not click table 2
        cfg.table_mode = TableMode::Specific;
        cfg.target_table = 1;
        assert_eq!(sm.step(&room, &cfg, t0), PlannedAction::None);
        cfg.target_table = 3;
        let a3 = sm.step(&room, &cfg, t0);
        assert!(matches!(
            a3,
            PlannedAction::ClickSpectateTable { table_index: 3, .. }
        ));
        sm.on_action_executed(&a3, t0);
        // Cooldown active
        assert_eq!(sm.step(&room, &cfg, t0), PlannedAction::None);

        // 2. SpectateDialog honors PlaybackMode
        cfg.playback_mode = PlaybackMode::FromCurrent;
        let t1 = t0 + Duration::from_secs(3);
        assert_eq!(
            sm.step(&ScreenState::SpectateDialog, &cfg, t1),
            PlannedAction::None
        );
        let ad = sm.step(&ScreenState::SpectateDialog, &cfg, t1);
        assert!(matches!(
            ad,
            PlannedAction::ClickSpectateDialog {
                label: "現在のところから",
                ..
            }
        ));
        sm.on_action_executed(&ad, t1);
        assert!(!sm.log_opened_this_duel);
        assert!(!sm.speed_clicked_this_duel);

        // 3. InDuel opens log first, then presses speed button once, never twice
        let t2 = t1 + Duration::from_secs(3);
        let duel_closed = ScreenState::InDuel {
            log_state: LogButtonState::Closed,
            ncc_closed: 0.9,
            ncc_open: 0.1,
            speed_active: false,
        };
        assert_eq!(sm.step(&duel_closed, &cfg, t2), PlannedAction::None);
        let al = sm.step(&duel_closed, &cfg, t2);
        assert!(matches!(al, PlannedAction::ClickOpenLog { .. }));
        sm.on_action_executed(&al, t2);
        assert_eq!(sm.log_retry_count, 1);

        let duel_open = ScreenState::InDuel {
            log_state: LogButtonState::Open,
            ncc_closed: 0.1,
            ncc_open: 0.9,
            speed_active: false,
        };
        let t3 = t2 + Duration::from_secs(2);
        let asp = sm.step(&duel_open, &cfg, t3);
        assert!(sm.log_opened_this_duel);
        assert!(matches!(asp, PlannedAction::ClickSpeedButton { .. }));
        sm.on_action_executed(&asp, t3);
        assert_eq!(sm.speed_retry_count, 1);

        // Once speed_active == true is observed, lock speed_clicked_this_duel permanently
        let duel_open_fast = ScreenState::InDuel {
            log_state: LogButtonState::Open,
            ncc_closed: 0.1,
            ncc_open: 0.9,
            speed_active: true,
        };
        let t3b = t3 + Duration::from_secs(2);
        assert_eq!(sm.step(&duel_open_fast, &cfg, t3b), PlannedAction::None);
        assert!(sm.speed_clicked_this_duel);

        // Won't press log or speed again during the same duel even if UI flickers
        let t3c = t3b + Duration::from_secs(2);
        assert_eq!(sm.step(&duel_closed, &cfg, t3c), PlannedAction::None);

        // 4. Finished clicks OK and resets duel flags
        let t4 = t3c + Duration::from_secs(2);
        assert_eq!(
            sm.step(&ScreenState::Finished, &cfg, t4),
            PlannedAction::None
        );
        let af = sm.step(&ScreenState::Finished, &cfg, t4);
        assert!(matches!(af, PlannedAction::ClickFinishedOk { .. }));
        sm.on_action_executed(&af, t4);
        assert_eq!(sm.spectate_count, 1);
        assert!(!sm.log_opened_this_duel);
        assert!(!sm.speed_clicked_this_duel);
    }

    #[test]
    fn friend_mode_lifecycle() {
        let mut sm = StateMachine::default();
        let mut cfg = AppConfig::default();
        cfg.app_mode = AppMode::Friend;
        let t0 = Instant::now();

        // Friend mode ignores Room
        let room = sample_room(&[1]);
        assert_eq!(sm.step(&room, &cfg, t0), PlannedAction::None);
        assert_eq!(sm.step(&room, &cfg, t0), PlannedAction::None);

        // Home -> click friend button
        let home = ScreenState::Home { friend_dueling: true };
        assert_eq!(sm.step(&home, &cfg, t0), PlannedAction::None);
        let ah = sm.step(&home, &cfg, t0);
        assert!(matches!(ah, PlannedAction::ClickHomeFriendButton { .. }));
        sm.on_action_executed(&ah, t0);

        // FriendList -> click picked friend
        let t1 = t0 + Duration::from_secs(2);
        let flist = ScreenState::FriendList { rows: Vec::new() };
        let pick = Some((1u8, "プレイヤーA".to_string(), 0.74, 0.25));
        assert_eq!(sm.step_with_friend_pick(&flist, &cfg, t1, pick.clone()), PlannedAction::None);
        let ar = sm.step_with_friend_pick(&flist, &cfg, t1, pick);
        assert!(matches!(ar, PlannedAction::ClickFriendRow { row_index: 1, .. }));
        sm.on_action_executed(&ar, t1);

        // FriendModal (cannot spectate) -> Cancel
        let t2 = t1 + Duration::from_secs(2);
        let fm_no = ScreenState::FriendModal { can_spectate: false };
        assert_eq!(sm.step(&fm_no, &cfg, t2), PlannedAction::None);
        let ac = sm.step(&fm_no, &cfg, t2);
        assert!(matches!(ac, PlannedAction::ClickFriendModalCancel { .. }));
        sm.on_action_executed(&ac, t2);

        // Return to FriendList -> pick another friend -> FriendModal (can spectate) -> Spectate
        let t2b = t2 + Duration::from_secs(2);
        let pick2 = Some((2u8, "プレイヤーB".to_string(), 0.74, 0.34));
        assert_eq!(sm.step_with_friend_pick(&flist, &cfg, t2b, pick2.clone()), PlannedAction::None);
        let ar2 = sm.step_with_friend_pick(&flist, &cfg, t2b, pick2);
        assert!(matches!(ar2, PlannedAction::ClickFriendRow { row_index: 2, .. }));
        sm.on_action_executed(&ar2, t2b);

        let t3 = t2b + Duration::from_secs(2);
        let fm_ok = ScreenState::FriendModal { can_spectate: true };
        assert_eq!(sm.step(&fm_ok, &cfg, t3), PlannedAction::None);
        let aspec = sm.step(&fm_ok, &cfg, t3);
        assert!(matches!(aspec, PlannedAction::ClickFriendModalSpectate { .. }));
        sm.on_action_executed(&aspec, t3);
    }

    #[test]
    fn notice_ok_dialog_clicked_in_both_modes() {
        let t0 = Instant::now();
        for mode in [AppMode::Room, AppMode::Friend] {
            let mut sm = StateMachine::default();
            let mut cfg = AppConfig::default();
            cfg.app_mode = mode;
            assert_eq!(sm.step(&ScreenState::NoticeOkDialog, &cfg, t0), PlannedAction::None);
            let act = sm.step(&ScreenState::NoticeOkDialog, &cfg, t0);
            assert!(matches!(act, PlannedAction::ClickNoticeOk { .. }));
            sm.on_action_executed(&act, t0);
            assert_eq!(sm.step(&ScreenState::NoticeOkDialog, &cfg, t0), PlannedAction::None);
        }
    }

    #[test]
    fn friend_avoid_consecutive_logic() {
        let sig_a = FriendSignature {
            icon_rgb: [20u8; 12 * 12 * 3],
            name_luma: [50u8; 24 * 8],
        };
        let sig_b = FriendSignature {
            icon_rgb: [200u8; 12 * 12 * 3],
            name_luma: [180u8; 24 * 8],
        };
        let row_a = FriendRow {
            index: 1,
            y0: 0.2,
            y1: 0.27,
            click_nx: 0.74,
            click_ny: 0.235,
            in_duel: true,
            gold_sword: 0.05,
            signature: sig_a.clone(),
        };
        let row_b = FriendRow {
            index: 2,
            y0: 0.3,
            y1: 0.37,
            click_nx: 0.74,
            click_ny: 0.335,
            in_duel: true,
            gold_sword: 0.05,
            signature: sig_b,
        };

        let dummy_frame = Frame {
            width: 100,
            height: 100,
            bgra: vec![0u8; 100 * 100 * 4],
        };
        let rect = ContentRect {
            x: 0.0,
            y: 0.0,
            w: 100.0,
            h: 100.0,
        };
        let shared = Arc::new(Mutex::new(SharedState::new(AppConfig::default())));
        let mut cache = None;
        let mut cfg = AppConfig::default();
        cfg.app_mode = AppMode::Friend;
        cfg.friend_select_mode = FriendSelectMode::Random;
        cfg.avoid_consecutive_friend = true;

        // With 2 dueling friends and sig_a as previous, MUST pick row 2 (sig_b)
        for _ in 0..10 {
            let pick = select_friend_candidate(
                &dummy_frame,
                &rect,
                &[row_a.clone(), row_b.clone()],
                &cfg,
                None,
                Some(&sig_a),
                None,
                &mut cache,
                &shared,
            )
            .unwrap();
            assert_eq!(pick.0, 2);
        }

        // With only sig_a dueling, fallback MUST still spectate row 1
        let pick_only = select_friend_candidate(
            &dummy_frame,
            &rect,
            &[row_a],
            &cfg,
            None,
            Some(&sig_a),
            None,
            &mut cache,
            &shared,
        )
        .unwrap();
        assert_eq!(pick_only.0, 1);
    }

    #[test]
    fn manual_game_settings_ignored_when_not_reconnecting() {
        let t0 = Instant::now();
        for mode in [AppMode::Room, AppMode::Friend] {
            let mut sm = StateMachine::default();
            let mut cfg = AppConfig::default();
            cfg.app_mode = mode;

            assert_eq!(sm.step(&ScreenState::GameSettings, &cfg, t0), PlannedAction::None);
            assert_eq!(sm.step(&ScreenState::GameSettings, &cfg, t0), PlannedAction::None);
            assert_eq!(sm.step(&ScreenState::EndSpectateConfirm, &cfg, t0), PlannedAction::None);
            assert_eq!(sm.step(&ScreenState::EndSpectateConfirm, &cfg, t0), PlannedAction::None);
        }
    }

    #[test]
    fn freeze_reconnect_lifecycle_and_playback_override() {
        let mut sm = StateMachine::default();
        let mut cfg = AppConfig::default();
        cfg.app_mode = AppMode::Room;
        cfg.table_mode = TableMode::Auto;
        cfg.playback_mode = PlaybackMode::FromStart;
        cfg.reconnect_playback_mode = PlaybackMode::FromCurrent;
        let t0 = Instant::now();

        // Record that we entered TABLE 2
        let room = sample_room(&[1, 2]);
        assert_eq!(sm.step(&room, &cfg, t0), PlannedAction::None);
        let a_tbl = sm.step(&room, &cfg, t0);
        sm.on_action_executed(&a_tbl, t0);
        sm.last_room_table = Some(2);

        // Normal SpectateDialog uses playback_mode (FromStart)
        let t1 = t0 + Duration::from_secs(2);
        assert_eq!(sm.step(&ScreenState::SpectateDialog, &cfg, t1), PlannedAction::None);
        let a_norm = sm.step(&ScreenState::SpectateDialog, &cfg, t1);
        assert!(matches!(
            a_norm,
            PlannedAction::ClickSpectateDialog {
                label: "はじめから",
                ..
            }
        ));
        sm.on_action_executed(&a_norm, t1);

        // Trigger freeze reconnect while InDuel
        let t2 = t1 + Duration::from_secs(52);
        let duel = ScreenState::InDuel {
            log_state: LogButtonState::Open,
            ncc_closed: 0.1,
            ncc_open: 0.9,
            speed_active: true,
        };
        sm.start_freeze_reconnect();
        assert_eq!(sm.step(&duel, &cfg, t2), PlannedAction::None);
        let a_gear = sm.step(&duel, &cfg, t2);
        assert!(matches!(a_gear, PlannedAction::ClickDuelGear { .. }));
        sm.on_action_executed(&a_gear, t2);

        // GameSettings -> click 観戦終了
        let t3 = t2 + Duration::from_secs(2);
        assert_eq!(sm.step(&ScreenState::GameSettings, &cfg, t3), PlannedAction::None);
        let a_end = sm.step(&ScreenState::GameSettings, &cfg, t3);
        assert!(matches!(a_end, PlannedAction::ClickGameSettingsEnd { .. }));
        sm.on_action_executed(&a_end, t3);

        // EndSpectateConfirm -> click はい -> transitions to Rejoining
        let t4 = t3 + Duration::from_secs(2);
        assert_eq!(sm.step(&ScreenState::EndSpectateConfirm, &cfg, t4), PlannedAction::None);
        let a_yes = sm.step(&ScreenState::EndSpectateConfirm, &cfg, t4);
        assert!(matches!(a_yes, PlannedAction::ClickEndSpectateYes { .. }));
        sm.on_action_executed(&a_yes, t4);
        assert!(sm.is_rejoining(t4));

        // Room prefers last_room_table (TABLE 2) even though TABLE 1 is also open
        let t5 = t4 + Duration::from_secs(3);
        assert_eq!(sm.step(&room, &cfg, t5), PlannedAction::None);
        let a_rejoin_tbl = sm.step(&room, &cfg, t5);
        assert!(matches!(
            a_rejoin_tbl,
            PlannedAction::ClickSpectateTable { table_index: 2, .. }
        ));
        sm.on_action_executed(&a_rejoin_tbl, t5);

        // SpectateDialog during Rejoining uses reconnect_playback_mode (FromCurrent)
        let t6 = t5 + Duration::from_secs(2);
        assert_eq!(sm.step(&ScreenState::SpectateDialog, &cfg, t6), PlannedAction::None);
        let a_rejoin_dlg = sm.step(&ScreenState::SpectateDialog, &cfg, t6);
        assert!(matches!(
            a_rejoin_dlg,
            PlannedAction::ClickSpectateDialog {
                label: "再接続: 現在のところから",
                ..
            }
        ));
        sm.on_action_executed(&a_rejoin_dlg, t6);
        assert_eq!(sm.reconnect_phase, ReconnectPhase::None);

        // Subsequent normal SpectateDialog returns to playback_mode (FromStart)
        let t7 = t6 + Duration::from_secs(3);
        let a_after = sm.step(&ScreenState::SpectateDialog, &cfg, t7);
        assert!(matches!(
            a_after,
            PlannedAction::ClickSpectateDialog {
                label: "はじめから",
                ..
            }
        ));
    }

    #[test]
    fn server_error_retry_clicked_in_both_modes() {
        let t0 = Instant::now();
        for mode in [AppMode::Room, AppMode::Friend] {
            let mut sm = StateMachine::default();
            let mut cfg = AppConfig::default();
            cfg.app_mode = mode;

            assert_eq!(
                sm.step(&ScreenState::ServerErrorRetry, &cfg, t0),
                PlannedAction::None
            );
            let act = sm.step(&ScreenState::ServerErrorRetry, &cfg, t0);
            assert!(matches!(act, PlannedAction::ClickServerErrorRetry { .. }));
            sm.on_action_executed(&act, t0);

            // 3s cooldown active
            assert_eq!(
                sm.step(&ScreenState::ServerErrorRetry, &cfg, t0 + Duration::from_secs(2)),
                PlannedAction::None
            );
            assert!(matches!(
                sm.step(&ScreenState::ServerErrorRetry, &cfg, t0 + Duration::from_secs(3)),
                PlannedAction::ClickServerErrorRetry { .. }
            ));

            // EndSpectateConfirm must STILL be ignored when not reconnecting
            let mut sm2 = StateMachine::default();
            assert_eq!(
                sm2.step(&ScreenState::EndSpectateConfirm, &cfg, t0),
                PlannedAction::None
            );
            assert_eq!(
                sm2.step(&ScreenState::EndSpectateConfirm, &cfg, t0),
                PlannedAction::None
            );
        }
    }

    #[test]
    fn friend_refresh_interval_and_backoff_lifecycle() {
        let mut sm = StateMachine::default();
        let mut cfg = AppConfig::default();
        cfg.app_mode = AppMode::Friend;
        cfg.friend_refresh_secs = 15;
        cfg.friend_backoff_enabled = true;
        cfg.friend_backoff_after_count = 2;
        cfg.friend_backoff_mins = 12;

        let flist = ScreenState::FriendList { rows: Vec::new() };
        let mut t = Instant::now();

        // Stabilize on FriendList
        assert_eq!(sm.step_with_friend_pick(&flist, &cfg, t, None), PlannedAction::None);
        assert_eq!(sm.step_with_friend_pick(&flist, &cfg, t, None), PlannedAction::None);
        assert_eq!(sm.current_friend_refresh_wait(&cfg), (Duration::from_secs(15), false));

        // 1st empty refresh after 15s
        t += Duration::from_secs(14);
        assert_eq!(sm.step_with_friend_pick(&flist, &cfg, t, None), PlannedAction::None);
        t += Duration::from_secs(1);
        let c1 = sm.step_with_friend_pick(&flist, &cfg, t, None);
        assert!(matches!(c1, PlannedAction::ClickFriendListClose { .. }));
        sm.on_action_executed(&c1, t);
        assert_eq!(sm.consecutive_empty_friend_refreshes, 1);

        // 2nd empty refresh after another 15s
        t += Duration::from_secs(2);
        assert_eq!(sm.step_with_friend_pick(&flist, &cfg, t, None), PlannedAction::None);
        t += Duration::from_secs(15);
        let c2 = sm.step_with_friend_pick(&flist, &cfg, t, None);
        assert!(matches!(c2, PlannedAction::ClickFriendListClose { .. }));
        sm.on_action_executed(&c2, t);
        assert_eq!(sm.consecutive_empty_friend_refreshes, 2);

        // Now backoff is active: 12 minutes!
        assert_eq!(sm.current_friend_refresh_wait(&cfg), (Duration::from_secs(12 * 60), true));
        t += Duration::from_secs(2);
        assert_eq!(sm.step_with_friend_pick(&flist, &cfg, t, None), PlannedAction::None);
        t += Duration::from_secs(12 * 60 - 1);
        assert_eq!(sm.step_with_friend_pick(&flist, &cfg, t, None), PlannedAction::None);

        // Disabling backoff immediately restores normal 15s interval
        cfg.friend_backoff_enabled = false;
        assert_eq!(sm.current_friend_refresh_wait(&cfg), (Duration::from_secs(15), false));
        cfg.friend_backoff_enabled = true;

        // Trigger extended refresh at full 12 min
        t += Duration::from_secs(1);
        assert!(matches!(
            sm.step_with_friend_pick(&flist, &cfg, t, None),
            PlannedAction::ClickFriendListClose { .. }
        ));

        // Picking a friend immediately resets backoff counter back to 0
        let pick = Some((1u8, "プレイヤーA".to_string(), 0.74, 0.25));
        let ar = sm.step_with_friend_pick(&flist, &cfg, t, pick);
        assert!(matches!(ar, PlannedAction::ClickFriendRow { .. }));
        assert_eq!(sm.consecutive_empty_friend_refreshes, 0);
        assert_eq!(sm.current_friend_refresh_wait(&cfg), (Duration::from_secs(15), false));
    }
}
