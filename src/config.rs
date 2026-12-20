use std::fs;
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppMode {
    Room,
    Friend,
}

impl AppMode {
    pub fn as_str(self) -> &'static str {
        match self {
            AppMode::Room => "room",
            AppMode::Friend => "friend",
        }
    }
    pub fn from_str(s: &str) -> Self {
        match s {
            "friend" => AppMode::Friend,
            _ => AppMode::Room,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FriendSelectMode {
    Random,
    ByName,
}

impl FriendSelectMode {
    pub fn as_str(self) -> &'static str {
        match self {
            FriendSelectMode::Random => "random",
            FriendSelectMode::ByName => "by_name",
        }
    }
    pub fn from_str(s: &str) -> Self {
        match s {
            "by_name" => FriendSelectMode::ByName,
            _ => FriendSelectMode::Random,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TableMode {
    Auto,
    Specific,
}

impl TableMode {
    pub fn as_str(self) -> &'static str {
        match self {
            TableMode::Auto => "auto",
            TableMode::Specific => "specific",
        }
    }
    pub fn from_str(s: &str) -> Self {
        match s {
            "specific" => TableMode::Specific,
            _ => TableMode::Auto,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlaybackMode {
    FromStart,
    FromCurrent,
}

impl PlaybackMode {
    pub fn as_str(self) -> &'static str {
        match self {
            PlaybackMode::FromStart => "from_start",
            PlaybackMode::FromCurrent => "from_current",
        }
    }
    pub fn from_str(s: &str) -> Self {
        match s {
            "from_current" => PlaybackMode::FromCurrent,
            _ => PlaybackMode::FromStart,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            PlaybackMode::FromStart => "はじめから",
            PlaybackMode::FromCurrent => "現在のところから",
        }
    }
    pub fn to_reconnect_index(self) -> i32 {
        match self {
            PlaybackMode::FromCurrent => 0,
            PlaybackMode::FromStart => 1,
        }
    }
    pub fn from_reconnect_index(idx: i32) -> Self {
        match idx {
            1 => PlaybackMode::FromStart,
            _ => PlaybackMode::FromCurrent,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClickMode {
    FocusAndRestore,
    ForegroundOnly,
}

impl ClickMode {
    pub fn as_str(self) -> &'static str {
        match self {
            ClickMode::FocusAndRestore => "focus_and_restore",
            ClickMode::ForegroundOnly => "foreground_only",
        }
    }
    pub fn from_str(s: &str) -> Self {
        match s {
            "foreground_only" | "post_message_only" => ClickMode::ForegroundOnly,
            _ => ClickMode::FocusAndRestore,
        }
    }
    pub fn to_index(self) -> i32 {
        match self {
            ClickMode::FocusAndRestore => 0,
            ClickMode::ForegroundOnly => 1,
        }
    }
    pub fn from_index(idx: i32) -> Self {
        match idx {
            1 => ClickMode::ForegroundOnly,
            _ => ClickMode::FocusAndRestore,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppConfig {
    pub app_mode: AppMode,
    pub table_mode: TableMode,
    pub target_table: u8,
    pub friend_select_mode: FriendSelectMode,
    pub target_friend_name: String,
    pub avoid_consecutive_friend: bool,
    pub friend_refresh_secs: u64,
    pub friend_backoff_enabled: bool,
    pub friend_backoff_after_count: u32,
    pub friend_backoff_mins: u64,
    pub playback_mode: PlaybackMode,
    pub auto_open_log: bool,
    pub auto_speed_up: bool,
    pub auto_reconnect_freeze: bool,
    pub freeze_timeout_secs: u64,
    pub reconnect_playback_mode: PlaybackMode,
    pub wait_enter_while_typing: bool,
    pub wait_idle_while_pointing: bool,
    pub click_mode: ClickMode,
    pub prevent_sleep: bool,
    pub poll_interval_ms: u64,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            app_mode: AppMode::Room,
            table_mode: TableMode::Auto,
            target_table: 1,
            friend_select_mode: FriendSelectMode::Random,
            target_friend_name: String::new(),
            avoid_consecutive_friend: true,
            friend_refresh_secs: 20,
            friend_backoff_enabled: true,
            friend_backoff_after_count: 5,
            friend_backoff_mins: 10,
            playback_mode: PlaybackMode::FromStart,
            auto_open_log: true,
            auto_speed_up: false,
            auto_reconnect_freeze: true,
            freeze_timeout_secs: 50,
            reconnect_playback_mode: PlaybackMode::FromCurrent,
            wait_enter_while_typing: true,
            wait_idle_while_pointing: true,
            click_mode: ClickMode::FocusAndRestore,
            prevent_sleep: true,
            poll_interval_ms: 350,
        }
    }
}

impl AppConfig {
    pub fn sanitized(mut self) -> Self {
        self.target_table = self.target_table.clamp(1, 4);
        self.friend_refresh_secs = self.friend_refresh_secs.clamp(5, 300);
        self.friend_backoff_after_count = self.friend_backoff_after_count.clamp(1, 50);
        self.friend_backoff_mins = self.friend_backoff_mins.clamp(10, 60);
        self.freeze_timeout_secs = self.freeze_timeout_secs.clamp(15, 300);
        self.poll_interval_ms = self.poll_interval_ms.clamp(150, 5000);
        self
    }

    pub fn to_json(&self) -> String {
        let c = self.clone().sanitized();
        format!(
            "{{\n  \"app_mode\": \"{}\",\n  \"table_mode\": \"{}\",\n  \"target_table\": {},\n  \"friend_select_mode\": \"{}\",\n  \"target_friend_name\": \"{}\",\n  \"avoid_consecutive_friend\": {},\n  \"friend_refresh_secs\": {},\n  \"friend_backoff_enabled\": {},\n  \"friend_backoff_after_count\": {},\n  \"friend_backoff_mins\": {},\n  \"playback_mode\": \"{}\",\n  \"auto_open_log\": {},\n  \"auto_speed_up\": {},\n  \"auto_reconnect_freeze\": {},\n  \"freeze_timeout_secs\": {},\n  \"reconnect_playback_mode\": \"{}\",\n  \"wait_enter_while_typing\": {},\n  \"wait_idle_while_pointing\": {},\n  \"click_mode\": \"{}\",\n  \"prevent_sleep\": {},\n  \"poll_interval_ms\": {}\n}}\n",
            c.app_mode.as_str(),
            c.table_mode.as_str(),
            c.target_table,
            c.friend_select_mode.as_str(),
            escape_json_string(&c.target_friend_name),
            c.avoid_consecutive_friend,
            c.friend_refresh_secs,
            c.friend_backoff_enabled,
            c.friend_backoff_after_count,
            c.friend_backoff_mins,
            c.playback_mode.as_str(),
            c.auto_open_log,
            c.auto_speed_up,
            c.auto_reconnect_freeze,
            c.freeze_timeout_secs,
            c.reconnect_playback_mode.as_str(),
            c.wait_enter_while_typing,
            c.wait_idle_while_pointing,
            c.click_mode.as_str(),
            c.prevent_sleep,
            c.poll_interval_ms
        )
    }

    pub fn from_json(text: &str) -> Self {
        let mut cfg = AppConfig::default();
        if let Some(v) = extract_json_string(text, "app_mode") {
            cfg.app_mode = AppMode::from_str(&v);
        }
        if let Some(v) = extract_json_string(text, "table_mode") {
            cfg.table_mode = TableMode::from_str(&v);
        }
        if let Some(v) = extract_json_u64(text, "target_table") {
            cfg.target_table = v.clamp(1, 4) as u8;
        }
        if let Some(v) = extract_json_string(text, "friend_select_mode") {
            cfg.friend_select_mode = FriendSelectMode::from_str(&v);
        }
        if let Some(v) = extract_json_string(text, "target_friend_name") {
            cfg.target_friend_name = v;
        }
        if let Some(v) = extract_json_bool(text, "avoid_consecutive_friend") {
            cfg.avoid_consecutive_friend = v;
        }
        if let Some(v) = extract_json_u64(text, "friend_refresh_secs") {
            cfg.friend_refresh_secs = v.clamp(5, 300);
        }
        if let Some(v) = extract_json_bool(text, "friend_backoff_enabled") {
            cfg.friend_backoff_enabled = v;
        }
        if let Some(v) = extract_json_u64(text, "friend_backoff_after_count") {
            cfg.friend_backoff_after_count = v.clamp(1, 50) as u32;
        }
        if let Some(v) = extract_json_u64(text, "friend_backoff_mins") {
            cfg.friend_backoff_mins = v.clamp(10, 60);
        }
        if let Some(v) = extract_json_string(text, "playback_mode") {
            cfg.playback_mode = PlaybackMode::from_str(&v);
        }
        if let Some(v) = extract_json_bool(text, "auto_open_log") {
            cfg.auto_open_log = v;
        }
        if let Some(v) = extract_json_bool(text, "auto_speed_up") {
            cfg.auto_speed_up = v;
        }
        if let Some(v) = extract_json_bool(text, "auto_reconnect_freeze") {
            cfg.auto_reconnect_freeze = v;
        }
        if let Some(v) = extract_json_u64(text, "freeze_timeout_secs") {
            cfg.freeze_timeout_secs = v.clamp(15, 300);
        }
        if let Some(v) = extract_json_string(text, "reconnect_playback_mode") {
            cfg.reconnect_playback_mode = PlaybackMode::from_str(&v);
        }
        if let Some(v) = extract_json_bool(text, "wait_enter_while_typing") {
            cfg.wait_enter_while_typing = v;
        }
        if let Some(v) = extract_json_bool(text, "wait_idle_while_pointing") {
            cfg.wait_idle_while_pointing = v;
        }
        if let Some(v) = extract_json_string(text, "click_mode") {
            cfg.click_mode = ClickMode::from_str(&v);
        }
        if let Some(v) = extract_json_bool(text, "prevent_sleep") {
            cfg.prevent_sleep = v;
        }
        if let Some(v) = extract_json_u64(text, "poll_interval_ms") {
            cfg.poll_interval_ms = v.clamp(150, 5000);
        }
        cfg.sanitized()
    }

    pub fn load_from_path(path: &Path) -> Self {
        match fs::read_to_string(path) {
            Ok(text) => Self::from_json(&text),
            Err(_) => Self::default(),
        }
    }

    pub fn save_to_path(&self, path: &Path) -> std::io::Result<()> {
        let content = self.to_json();
        fs::write(path, content.as_bytes())
    }
}

fn find_key_value_slice<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    let needle = format!("\"{}\"", key);
    let pos = text.find(&needle)?;
    let after_key = &text[pos + needle.len()..];
    let colon = after_key.find(':')?;
    let val_start = after_key[colon + 1..].trim_start();
    Some(val_start)
}

fn escape_json_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            other => out.push(other),
        }
    }
    out
}

fn extract_json_string(text: &str, key: &str) -> Option<String> {
    let s = find_key_value_slice(text, key)?;
    let rest = s.strip_prefix('"')?;
    let mut out = String::new();
    let mut chars = rest.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => return Some(out),
            '\\' => match chars.next() {
                Some('"') => out.push('"'),
                Some('\\') => out.push('\\'),
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some('t') => out.push('\t'),
                Some(other) => out.push(other),
                None => return None,
            },
            other => out.push(other),
        }
    }
    None
}

fn extract_json_bool(text: &str, key: &str) -> Option<bool> {
    let s = find_key_value_slice(text, key)?;
    if s.starts_with("true") {
        Some(true)
    } else if s.starts_with("false") {
        Some(false)
    } else {
        None
    }
}

fn extract_json_u64(text: &str, key: &str) -> Option<u64> {
    let s = find_key_value_slice(text, key)?;
    let end = s
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(s.len());
    if end == 0 {
        return None;
    }
    s[..end].parse::<u64>().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_roundtrip_and_clamp() {
        let cfg = AppConfig {
            app_mode: AppMode::Friend,
            table_mode: TableMode::Specific,
            target_table: 3,
            friend_select_mode: FriendSelectMode::ByName,
            target_friend_name: "デュエリストA, \"テストB\"".to_string(),
            avoid_consecutive_friend: false,
            friend_refresh_secs: 35,
            friend_backoff_enabled: false,
            friend_backoff_after_count: 8,
            friend_backoff_mins: 45,
            playback_mode: PlaybackMode::FromCurrent,
            auto_open_log: false,
            auto_speed_up: true,
            auto_reconnect_freeze: false,
            freeze_timeout_secs: 75,
            reconnect_playback_mode: PlaybackMode::FromStart,
            wait_enter_while_typing: false,
            wait_idle_while_pointing: false,
            click_mode: ClickMode::FocusAndRestore,
            prevent_sleep: false,
            poll_interval_ms: 500,
        };
        let json = cfg.to_json();
        let loaded = AppConfig::from_json(&json);
        assert_eq!(cfg, loaded);

        let broken = "{ \"target_table\": 99, \"poll_interval_ms\": 10, \"table_mode\": \"weird\" }";
        let fixed = AppConfig::from_json(broken);
        assert_eq!(fixed.app_mode, AppMode::Room);
        assert_eq!(fixed.table_mode, TableMode::Auto);
        assert_eq!(fixed.target_table, 4);
        assert_eq!(fixed.friend_select_mode, FriendSelectMode::Random);
        assert_eq!(fixed.poll_interval_ms, 150);
        assert_eq!(fixed.playback_mode, PlaybackMode::FromStart);
        assert!(fixed.auto_open_log);
        assert!(!fixed.auto_speed_up);
        assert!(fixed.auto_reconnect_freeze);
        assert_eq!(fixed.freeze_timeout_secs, 50);
        assert_eq!(fixed.reconnect_playback_mode, PlaybackMode::FromCurrent);
        assert!(fixed.wait_enter_while_typing);
        assert!(fixed.wait_idle_while_pointing);
        assert!(fixed.avoid_consecutive_friend);
        assert_eq!(fixed.friend_refresh_secs, 20);
        assert!(fixed.friend_backoff_enabled);
        assert_eq!(fixed.friend_backoff_after_count, 5);
        assert_eq!(fixed.friend_backoff_mins, 10);

        let f_clamped_lo = AppConfig::from_json(
            "{ \"friend_refresh_secs\": 1, \"friend_backoff_after_count\": 0, \"friend_backoff_mins\": 3 }",
        );
        assert_eq!(f_clamped_lo.friend_refresh_secs, 5);
        assert_eq!(f_clamped_lo.friend_backoff_after_count, 1);
        assert_eq!(f_clamped_lo.friend_backoff_mins, 10);

        let f_clamped_hi = AppConfig::from_json(
            "{ \"friend_refresh_secs\": 999, \"friend_backoff_after_count\": 200, \"friend_backoff_mins\": 120 }",
        );
        assert_eq!(f_clamped_hi.friend_refresh_secs, 300);
        assert_eq!(f_clamped_hi.friend_backoff_after_count, 50);
        assert_eq!(f_clamped_hi.friend_backoff_mins, 60);

        let too_low = AppConfig::from_json("{ \"freeze_timeout_secs\": 5 }");
        assert_eq!(too_low.freeze_timeout_secs, 15);
        let too_high = AppConfig::from_json("{ \"freeze_timeout_secs\": 999 }");
        assert_eq!(too_high.freeze_timeout_secs, 300);

        let legacy = AppConfig::from_json("{ \"click_mode\": \"smart_background\" }");
        assert_eq!(legacy.click_mode, ClickMode::FocusAndRestore);
        let legacy2 = AppConfig::from_json("{ \"click_mode\": \"post_message_only\" }");
        assert_eq!(legacy2.click_mode, ClickMode::ForegroundOnly);
    }
}
