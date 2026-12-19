use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::win32::{
    any_pointer_button_down, foreground_has_text_caret, get_cursor_pos_point, get_last_input_tick,
    GetAsyncKeyState,
};

pub const ENTER_SETTLE_MS: u64 = 180;
pub const IDLE_TIMEOUT_SECS: u64 = 15;
pub const POINTER_SETTLE_MS: u64 = 700;
pub const SELF_ACTION_SUPPRESS_MS: u64 = 350;
pub const BURST_WINDOW_MS: u64 = 1200;
pub const BURST_MIN_KEYS: usize = 3;
pub const BURST_MIN_DISTINCT: usize = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TypingWaitStatus {
    Ready,
    WaitingForEnter,
    SettlingAfterEnter,
}

/// Pure typing state machine (unit-testable without Win32 calls).
/// Avoids false triggers on single-key drawing shortcuts (B/E/P/Space/[/]) while still entering
/// Enter-wait immediately in native caret fields or after a short burst of distinct alphanumeric keys.
#[derive(Clone, Debug, Default)]
pub struct TypingStateMachine {
    typing_active: bool,
    last_typing_at: Option<Instant>,
    enter_pressed_at: Option<Instant>,
    recent_alnum: Vec<(Instant, i32)>,
}

impl TypingStateMachine {
    pub fn on_key_event(&mut self, now: Instant, vk: i32, is_alnum: bool, has_caret: bool) {
        if self.typing_active {
            self.last_typing_at = Some(now);
            self.enter_pressed_at = None;
            return;
        }
        if !is_alnum {
            return;
        }
        if has_caret {
            self.typing_active = true;
            self.last_typing_at = Some(now);
            self.enter_pressed_at = None;
            self.recent_alnum.clear();
            return;
        }

        self.recent_alnum
            .retain(|&(t, _)| now.duration_since(t) <= Duration::from_millis(BURST_WINDOW_MS));
        self.recent_alnum.push((now, vk));

        if self.recent_alnum.len() >= BURST_MIN_KEYS {
            let mut distinct = Vec::with_capacity(self.recent_alnum.len());
            for &(_, k) in &self.recent_alnum {
                if !distinct.contains(&k) {
                    distinct.push(k);
                }
            }
            if distinct.len() >= BURST_MIN_DISTINCT {
                self.typing_active = true;
                self.last_typing_at = Some(now);
                self.enter_pressed_at = None;
                self.recent_alnum.clear();
            }
        }
    }

    pub fn on_enter_key(&mut self, now: Instant) {
        self.recent_alnum.clear();
        if self.typing_active {
            self.enter_pressed_at = Some(now);
        }
    }

    pub fn check_status(&mut self, now: Instant) -> TypingWaitStatus {
        if !self.typing_active {
            return TypingWaitStatus::Ready;
        }

        if let Some(t_enter) = self.enter_pressed_at {
            if now.duration_since(t_enter) >= Duration::from_millis(ENTER_SETTLE_MS) {
                self.typing_active = false;
                self.enter_pressed_at = None;
                self.last_typing_at = None;
                self.recent_alnum.clear();
                return TypingWaitStatus::Ready;
            }
            return TypingWaitStatus::SettlingAfterEnter;
        }

        if let Some(t_last) = self.last_typing_at {
            if now.duration_since(t_last) >= Duration::from_secs(IDLE_TIMEOUT_SECS) {
                self.typing_active = false;
                self.last_typing_at = None;
                self.recent_alnum.clear();
                return TypingWaitStatus::Ready;
            }
        }

        TypingWaitStatus::WaitingForEnter
    }
}

/// Pure pointer / pen-tablet idle state machine (unit-testable without Win32 calls).
#[derive(Clone, Debug, Default)]
pub struct PointerStateMachine {
    last_activity_at: Option<Instant>,
    button_down: bool,
    suppress_until: Option<Instant>,
}

impl PointerStateMachine {
    pub fn mark_self_action(&mut self, now: Instant) {
        self.suppress_until = Some(now + Duration::from_millis(SELF_ACTION_SUPPRESS_MS));
    }

    pub fn on_sample(
        &mut self,
        now: Instant,
        cursor_moved: bool,
        btn_down: bool,
        os_input_advanced: bool,
    ) {
        self.button_down = btn_down;
        if btn_down {
            self.last_activity_at = Some(now);
            return;
        }
        let suppressed = self.suppress_until.is_some_and(|u| now < u);
        if suppressed {
            return;
        }
        if cursor_moved || os_input_advanced {
            self.last_activity_at = Some(now);
        }
    }

    pub fn is_busy(&self, now: Instant) -> bool {
        if self.button_down {
            return true;
        }
        match self.last_activity_at {
            Some(t) => now.duration_since(t) < Duration::from_millis(POINTER_SETTLE_MS),
            None => false,
        }
    }
}

/// Lightweight polling monitor using `GetAsyncKeyState` + `GetCursorPos` + `GetLastInputInfo`
/// (no global hook, never logs key contents).
pub struct KeyboardMonitor {
    state: Arc<Mutex<TypingStateMachine>>,
    pointer: Arc<Mutex<PointerStateMachine>>,
    running: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}

impl KeyboardMonitor {
    pub fn start() -> Self {
        let state = Arc::new(Mutex::new(TypingStateMachine::default()));
        let pointer = Arc::new(Mutex::new(PointerStateMachine::default()));
        let running = Arc::new(AtomicBool::new(true));
        let st_clone = Arc::clone(&state);
        let ptr_clone = Arc::clone(&pointer);
        let run_clone = Arc::clone(&running);

        let worker = thread::spawn(move || {
            poll_loop(st_clone, ptr_clone, run_clone);
        });

        Self {
            state,
            pointer,
            running,
            worker: Some(worker),
        }
    }

    pub fn check_status(&self) -> TypingWaitStatus {
        let now = Instant::now();
        match self.state.lock() {
            Ok(mut sm) => sm.check_status(now),
            Err(_) => TypingWaitStatus::Ready,
        }
    }

    pub fn check_pointer_busy(&self) -> bool {
        let now = Instant::now();
        match self.pointer.lock() {
            Ok(pm) => pm.is_busy(now),
            Err(_) => false,
        }
    }

    pub fn mark_self_action(&self) {
        let now = Instant::now();
        if let Ok(mut pm) = self.pointer.lock() {
            pm.mark_self_action(now);
        }
    }
}

impl Drop for KeyboardMonitor {
    fn drop(&mut self) {
        self.running.store(false, Ordering::SeqCst);
        if let Some(h) = self.worker.take() {
            let _ = h.join();
        }
    }
}

fn is_key_down(vk: i32) -> bool {
    unsafe { (GetAsyncKeyState(vk) as u16 & 0x8000) != 0 }
}

fn is_key_pressed_edge_or_bit(vk: i32, prev_down: bool) -> (bool, bool) {
    let raw = unsafe { GetAsyncKeyState(vk) as u16 };
    let down = (raw & 0x8000) != 0;
    let was_pressed = (raw & 0x0001) != 0;
    let triggered = (down && !prev_down) || was_pressed;
    (down, triggered)
}

fn collect_typing_vks() -> Vec<i32> {
    let mut vks = Vec::with_capacity(80);
    // 0-9
    for vk in 0x30..=0x39 {
        vks.push(vk);
    }
    // A-Z
    for vk in 0x41..=0x5A {
        vks.push(vk);
    }
    // Numpad 0-9
    for vk in 0x60..=0x69 {
        vks.push(vk);
    }
    // Punctuation / OEM keys
    for vk in 0xBA..=0xC0 {
        vks.push(vk);
    }
    for vk in 0xDB..=0xDF {
        vks.push(vk);
    }
    vks.push(0xE2);
    // Editing / IME keys (excluding F8/F9)
    vks.extend_from_slice(&[
        0x20, // VK_SPACE
        0x08, // VK_BACK
        0x2E, // VK_DELETE
        0x09, // VK_TAB
        0x1C, // VK_CONVERT
        0x1D, // VK_NONCONVERT
        0x19, // VK_KANJI
        0x15, // VK_KANA
    ]);
    vks
}

fn is_alnum_vk(vk: i32) -> bool {
    (0x30..=0x39).contains(&vk)
        || (0x41..=0x5A).contains(&vk)
        || (0x60..=0x69).contains(&vk)
}

fn poll_loop(
    state: Arc<Mutex<TypingStateMachine>>,
    pointer: Arc<Mutex<PointerStateMachine>>,
    running: Arc<AtomicBool>,
) {
    let typing_vks = collect_typing_vks();
    let mut prev_typing = vec![false; typing_vks.len()];

    // Drain initial sticky low bits from keys pressed before start
    for (i, &vk) in typing_vks.iter().enumerate() {
        let (down, _) = is_key_pressed_edge_or_bit(vk, false);
        prev_typing[i] = down;
    }
    let (mut prev_enter, _) = is_key_pressed_edge_or_bit(0x0D, false);
    let mut prev_cursor = get_cursor_pos_point();
    let mut prev_last_input = get_last_input_tick();

    while running.load(Ordering::SeqCst) {
        let modifier_held =
            is_key_down(0x11) // VK_CONTROL
                || is_key_down(0x12) // VK_MENU (Alt)
                || is_key_down(0x5B) // VK_LWIN
                || is_key_down(0x5C); // VK_RWIN

        let mut triggered_vks: Vec<i32> = Vec::new();
        for (i, &vk) in typing_vks.iter().enumerate() {
            let (down, triggered) = is_key_pressed_edge_or_bit(vk, prev_typing[i]);
            prev_typing[i] = down;
            if triggered && !modifier_held {
                triggered_vks.push(vk);
            }
        }
        let saw_typing = !triggered_vks.is_empty();

        let (e_down, e_triggered) = is_key_pressed_edge_or_bit(0x0D, prev_enter); // VK_RETURN
        prev_enter = e_down;

        let cur_cursor = get_cursor_pos_point();
        let cursor_moved = match (prev_cursor, cur_cursor) {
            (Some(a), Some(b)) => a != b,
            _ => false,
        };
        prev_cursor = cur_cursor;

        let btn_down = any_pointer_button_down();

        let cur_last_input = get_last_input_tick();
        let os_input_advanced = match (prev_last_input, cur_last_input) {
            (Some(a), Some(b)) => b != a && !saw_typing && !e_triggered,
            _ => false,
        };
        prev_last_input = cur_last_input;

        let now = Instant::now();
        if saw_typing || (e_triggered && !modifier_held) {
            let has_caret = if saw_typing {
                foreground_has_text_caret()
            } else {
                false
            };
            if let Ok(mut sm) = state.lock() {
                for vk in triggered_vks {
                    sm.on_key_event(now, vk, is_alnum_vk(vk), has_caret);
                }
                if e_triggered && !modifier_held && !saw_typing {
                    sm.on_enter_key(now);
                }
            }
        }
        if let Ok(mut pm) = pointer.lock() {
            pm.on_sample(now, cursor_moved, btn_down, os_input_advanced);
        }

        thread::sleep(Duration::from_millis(15));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_shortcut_and_repeated_keys_do_not_trigger_typing() {
        let mut sm = TypingStateMachine::default();
        let t0 = Instant::now();

        // Single-key drawing tool shortcuts (B, E, Space, [, ])
        sm.on_key_event(t0, b'B' as i32, true, false);
        assert_eq!(sm.check_status(t0), TypingWaitStatus::Ready);

        sm.on_key_event(t0 + Duration::from_millis(200), b'E' as i32, true, false);
        assert_eq!(sm.check_status(t0 + Duration::from_millis(200)), TypingWaitStatus::Ready);

        sm.on_key_event(t0 + Duration::from_millis(300), 0x20, false, false); // Space
        sm.on_key_event(t0 + Duration::from_millis(350), 0xDB, false, false); // [
        sm.on_key_event(t0 + Duration::from_millis(400), 0xDD, false, false); // ]
        assert_eq!(sm.check_status(t0 + Duration::from_millis(400)), TypingWaitStatus::Ready);

        // Repeated same key (e.g. Z pressed 4 times) must NOT trigger typing
        let t1 = t0 + Duration::from_secs(3);
        for i in 0..4 {
            sm.on_key_event(t1 + Duration::from_millis(i * 150), b'Z' as i32, true, false);
            assert_eq!(sm.check_status(t1 + Duration::from_millis(i * 150)), TypingWaitStatus::Ready);
        }
    }

    #[test]
    fn continuous_typing_triggers_and_waits_for_enter() {
        let mut sm = TypingStateMachine::default();
        let t0 = Instant::now();

        // Typing "KON" without native caret (e.g. Discord / browser)
        sm.on_key_event(t0, b'K' as i32, true, false);
        assert_eq!(sm.check_status(t0), TypingWaitStatus::Ready);
        sm.on_key_event(t0 + Duration::from_millis(120), b'O' as i32, true, false);
        assert_eq!(sm.check_status(t0 + Duration::from_millis(120)), TypingWaitStatus::Ready);
        sm.on_key_event(t0 + Duration::from_millis(240), b'N' as i32, true, false);
        assert_eq!(
            sm.check_status(t0 + Duration::from_millis(240)),
            TypingWaitStatus::WaitingForEnter
        );

        let t_enter = t0 + Duration::from_secs(2);
        sm.on_enter_key(t_enter);
        assert_eq!(
            sm.check_status(t_enter + Duration::from_millis(50)),
            TypingWaitStatus::SettlingAfterEnter
        );
        assert_eq!(
            sm.check_status(t_enter + Duration::from_millis(ENTER_SETTLE_MS)),
            TypingWaitStatus::Ready
        );
    }

    #[test]
    fn caret_present_triggers_on_first_key() {
        let mut sm = TypingStateMachine::default();
        let t0 = Instant::now();

        sm.on_key_event(t0, b'A' as i32, true, true);
        assert_eq!(sm.check_status(t0), TypingWaitStatus::WaitingForEnter);

        let t_enter = t0 + Duration::from_secs(1);
        sm.on_enter_key(t_enter);
        assert_eq!(
            sm.check_status(t_enter + Duration::from_millis(ENTER_SETTLE_MS)),
            TypingWaitStatus::Ready
        );
    }

    #[test]
    fn typing_continues_after_enter_within_settle_window() {
        let mut sm = TypingStateMachine::default();
        let t0 = Instant::now();

        sm.on_key_event(t0, b'A' as i32, true, true);
        let t_enter = t0 + Duration::from_millis(500);
        sm.on_enter_key(t_enter);
        assert_eq!(
            sm.check_status(t_enter + Duration::from_millis(60)),
            TypingWaitStatus::SettlingAfterEnter
        );

        // User starts typing again before settle window ends -> keep waiting for next Enter
        sm.on_key_event(t_enter + Duration::from_millis(90), b'B' as i32, true, false);
        assert_eq!(
            sm.check_status(t_enter + Duration::from_millis(300)),
            TypingWaitStatus::WaitingForEnter
        );

        let t_enter2 = t_enter + Duration::from_secs(1);
        sm.on_enter_key(t_enter2);
        assert_eq!(
            sm.check_status(t_enter2 + Duration::from_millis(ENTER_SETTLE_MS + 10)),
            TypingWaitStatus::Ready
        );
    }

    #[test]
    fn typing_idle_timeout_safety() {
        let mut sm = TypingStateMachine::default();
        let t0 = Instant::now();

        sm.on_key_event(t0, b'A' as i32, true, true);
        assert_eq!(
            sm.check_status(t0 + Duration::from_secs(IDLE_TIMEOUT_SECS - 1)),
            TypingWaitStatus::WaitingForEnter
        );
        assert_eq!(
            sm.check_status(t0 + Duration::from_secs(IDLE_TIMEOUT_SECS)),
            TypingWaitStatus::Ready
        );
    }

    #[test]
    fn pointer_waits_while_moving_or_holding_then_releases_after_settle() {
        let mut pm = PointerStateMachine::default();
        let t0 = Instant::now();

        assert!(!pm.is_busy(t0));

        // Pen hovering / moving
        pm.on_sample(t0, true, false, false);
        assert!(pm.is_busy(t0 + Duration::from_millis(200)));
        assert!(!pm.is_busy(t0 + Duration::from_millis(POINTER_SETTLE_MS)));

        // Pen tip / button held down stays busy even after settle time
        let t1 = t0 + Duration::from_secs(1);
        pm.on_sample(t1, false, true, false);
        assert!(pm.is_busy(t1 + Duration::from_secs(5)));

        // Released -> waits POINTER_SETTLE_MS before Ready
        let t2 = t1 + Duration::from_secs(6);
        pm.on_sample(t2, false, false, false);
        assert!(!pm.is_busy(t2 + Duration::from_millis(POINTER_SETTLE_MS)));
    }

    #[test]
    fn pointer_resets_if_pen_approaches_again_before_settle() {
        let mut pm = PointerStateMachine::default();
        let t0 = Instant::now();

        pm.on_sample(t0, true, false, false);
        let t1 = t0 + Duration::from_millis(POINTER_SETTLE_MS - 100);
        assert!(pm.is_busy(t1));

        // Pen sends Windows Ink packet / hover update before settle ends
        pm.on_sample(t1, false, false, true);
        assert!(pm.is_busy(t1 + Duration::from_millis(POINTER_SETTLE_MS - 50)));
        assert!(!pm.is_busy(t1 + Duration::from_millis(POINTER_SETTLE_MS)));
    }

    #[test]
    fn pointer_ignores_self_click_movement() {
        let mut pm = PointerStateMachine::default();
        let t0 = Instant::now();

        pm.mark_self_action(t0);
        pm.on_sample(t0 + Duration::from_millis(50), true, false, true);
        assert!(!pm.is_busy(t0 + Duration::from_millis(100)));

        // Real user movement after suppression window ends IS detected
        let t1 = t0 + Duration::from_millis(SELF_ACTION_SUPPRESS_MS + 10);
        pm.on_sample(t1, true, false, false);
        assert!(pm.is_busy(t1 + Duration::from_millis(100)));
    }
}
