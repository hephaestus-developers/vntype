//! Cài đặt dịch vụ `org.freedesktop.IBus.Engine` bằng Rust thuần sử dụng [`AdapterController`].

use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::process::Stdio;
use std::time::{Duration, Instant, SystemTime};

use vntype_adapter::{AdapterController, Effect, char_to_utf16_offset};
use vntype_config::{
    Config, ToneStyle, UnicodeForm, ensure_macros_file, load_config_or_default, load_macros_file,
    macros_path_for_config, save_config_atomic,
};
use vntype_engine::{FieldKind, Key, OutputMode};

use crate::keymap::{IBUS_RELEASE_MASK, IBUS_SYSTEM_MODIFIER_MASK, translate_ibus_key};

#[cfg(all(debug_assertions, not(test)))]
fn write_debug_log(msg: &str) {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    use std::sync::{Mutex, OnceLock};
    use std::time::{SystemTime, UNIX_EPOCH};

    static LOG_FILE: OnceLock<Mutex<Option<std::fs::File>>> = OnceLock::new();
    let lock = LOG_FILE.get_or_init(|| {
        Mutex::new(
            std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .mode(0o600)
                .open("/tmp/vntype-ibus-debug.log")
                .ok(),
        )
    });
    if let Ok(mut guard) = lock.lock()
        && let Some(f) = guard.as_mut()
    {
        let elapsed = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
        let _ = writeln!(f, "[{}.{:03}] {msg}", elapsed.as_secs(), elapsed.subsec_millis());
    }
}

macro_rules! debug_log {
    ($($arg:tt)*) => {
        #[cfg(all(debug_assertions, not(test)))]
        write_debug_log(&format!($($arg)*));
    };
}

/// Tín hiệu đầu ra phát từ dịch vụ IBus Engine xuống IBus Daemon qua D-Bus.
#[derive(Debug, Clone, PartialEq)]
pub enum IbusSignal {
    /// Cập nhật chuỗi gạch chân (`UpdatePreeditText(text, cursor_utf16, visible)`).
    UpdatePreeditText {
        /// Nội dung văn bản gạch chân.
        text: String,
        /// Vị trí con trỏ theo đơn vị UTF-16.
        cursor_utf16: u32,
        /// Trạng thái hiển thị.
        visible: bool,
    },
    /// Ẩn vùng gạch chân (`HidePreeditText`).
    HidePreeditText,
    /// Chốt văn bản vào ứng dụng (`CommitText(text)`).
    CommitText {
        /// Chuỗi văn bản cần chốt.
        text: String,
    },
    /// Xoá văn bản xung quanh con trỏ (`DeleteSurroundingText(offset_chars, nchars)`).
    DeleteSurroundingText {
        /// Độ lệch điểm bắt đầu xoá (số nguyên âm tính từ con trỏ).
        offset_chars: i32,
        /// Số lượng ký tự Unicode (`char`) cần xoá.
        nchars: u32,
    },
    /// Chuyển tiếp sự kiện phím về cho ứng dụng (`ForwardKeyEvent(keyval, keycode, state)`).
    ForwardKeyEvent {
        /// Mã keyval của IBus.
        keyval: u32,
        /// Mã phím vật lý (keycode).
        keycode: u32,
        /// Cờ trạng thái modifier.
        state: u32,
    },
    /// Đăng ký toàn bộ menu thuộc tính (`RegisterProperties`) với IBus.
    RegisterMenu {
        /// Ảnh chụp cấu hình hiện tại.
        config: Box<Config>,
    },
    /// Cập nhật trạng thái menu thuộc tính (`UpdateProperty`) khi người dùng đổi cấu hình.
    UpdateMenu {
        /// Khoá thuộc tính vừa được kích hoạt.
        changed_key: String,
        /// Ảnh chụp cấu hình hiện tại.
        config: Box<Config>,
    },
}

/// Bộ xử lý giao thức IBus Engine bọc quanh [`AdapterController`].
pub struct IbusEngineService {
    controller: AdapterController,
    base_config: Config,
    config_path: PathBuf,
    config_mtime: Option<SystemTime>,
    macros_path: PathBuf,
    macros_mtime: Option<SystemTime>,
    file_macros: HashMap<String, String>,
    last_reload_check: Option<Instant>,
    signals: Vec<IbusSignal>,
    holding_eaten_backspace: bool,
    preedit_visible: bool,
    pending_commit_suffix: Option<String>,
    /// Từ ngay trước con trỏ theo ảnh chụp surrounding gần nhất.
    last_surrounding_word: String,
    /// Các trạng thái cũ của từ đang sửa mà app có thể báo lại trễ.
    stale_words: VecDeque<String>,
    /// Loại ô nhập gần nhất; ibus-daemon không gửi lại nếu giá trị không đổi khi focus quay về.
    content_kind: FieldKind,
    supports_preedit: bool,
    supports_surrounding: bool,
    client_preedit: bool,
}

/// Cấu hình để gõ: thêm `macros.txt` và luôn bật tiếng Việt.
///
/// IBus lo việc chuyển bộ gõ, nên đã chọn VNType nghĩa là muốn gõ tiếng Việt; `default_vietnamese`
/// chỉ dành cho nền tảng tự chuyển Việt/Anh và vẫn được giữ nguyên khi lưu `base_config`.
fn typing_config(base: &Config, file_macros: &HashMap<String, String>) -> Config {
    Config { default_vietnamese: true, ..base.with_file_macros(file_macros) }
}

impl IbusEngineService {
    /// Khởi tạo dịch vụ IBus Engine với đường dẫn tệp cấu hình `config_path`.
    pub fn new(config_path: PathBuf) -> Self {
        let base_config = load_config_or_default(&config_path);
        let config_mtime = std::fs::metadata(&config_path).and_then(|m| m.modified()).ok();
        let macros_path = macros_path_for_config(&config_path);
        let macros_mtime = std::fs::metadata(&macros_path).and_then(|m| m.modified()).ok();
        let file_macros = load_macros_file(&macros_path);
        let merged = typing_config(&base_config, &file_macros);
        IbusEngineService {
            controller: AdapterController::new(merged, OutputMode::Preedit),
            base_config,
            config_path,
            config_mtime,
            macros_path,
            macros_mtime,
            file_macros,
            last_reload_check: None,
            signals: Vec::new(),
            holding_eaten_backspace: false,
            preedit_visible: false,
            pending_commit_suffix: None,
            last_surrounding_word: String::new(),
            stale_words: VecDeque::new(),
            content_kind: FieldKind::Text,
            supports_preedit: true,
            supports_surrounding: true,
            client_preedit: true,
        }
    }

    /// Lấy và xoá danh sách các tín hiệu D-Bus vừa phát sinh.
    pub fn drain_signals(&mut self) -> Vec<IbusSignal> {
        std::mem::take(&mut self.signals)
    }

    /// Xử lý phương thức D-Bus `ProcessKeyEvent(keyval, keycode, state) -> bool`.
    ///
    /// Trả về `true` nếu phím đã được bộ gõ tiêu thụ, `false` nếu trả phím về cho ứng dụng.
    pub fn process_key_event(&mut self, keyval: u32, keycode: u32, state: u32) -> bool {
        if keyval == 0xff08 && (state & IBUS_RELEASE_MASK) != 0 {
            self.holding_eaten_backspace = false;
            return false;
        }
        let Some(ev) = translate_ibus_key(keyval, state) else {
            return false;
        };
        // Trên Linux/IBus việc chuyển bộ gõ do desktop/IBus đảm nhận;
        // không chặn Alt+, hoặc Alt+Z của ứng dụng/hệ thống, nhưng vẫn chốt preedit đang mở nếu có.
        if ev.alt && !ev.ctrl && !ev.meta && matches!(ev.key, Key::Char(',' | 'z' | 'Z')) {
            self.holding_eaten_backspace = false;
            self.pending_commit_suffix = None;
            if self.controller.has_display_text() {
                let effects = self.controller.flush();
                self.apply_effects(effects, 0, 0, 0);
            }
            return false;
        }
        self.reload_config_if_needed(false);
        if keyval == 0xff08 {
            self.pending_commit_suffix = None;
        }
        let word_before = if self.controller.has_display_text() {
            self.controller.display_text()
        } else {
            self.last_surrounding_word.clone()
        };
        let effects = self.controller.process_key(ev.clone(), keyval);
        self.track_stale_words(word_before, &effects);
        let handled = self.apply_effects(effects, keyval, keycode, state);
        if keyval == 0xff08 && (state & IBUS_SYSTEM_MODIFIER_MASK) == 0 {
            if handled {
                self.holding_eaten_backspace = true;
            }
        } else {
            self.holding_eaten_backspace = false;
        }
        if self.controller.session().field_kind() == FieldKind::Password {
            return handled; // không ghi phím mật khẩu vào log debug
        }
        debug_log!(
            "KEY keyval={keyval:#x} keycode={keycode} state={state:#x} ev={ev:?} -> handled={handled} display={:?} adopted={} signals={:?}",
            self.controller.display_text(),
            self.controller.session().is_adopted(),
            self.signals,
        );
        handled
    }

    /// Xử lý tín hiệu `SetSurroundingText(text, cursor_chars, anchor_chars)` từ IBus.
    pub fn set_surrounding_text(&mut self, text: &str, cursor_chars: u32, anchor_chars: u32) {
        if !self.supports_surrounding {
            return;
        }
        if self.controller.has_display_text() {
            // Từ đã nạp lại (adopted) nằm trong app nên con trỏ có thể rời đi; preedit thì không.
            if !self.controller.session().is_adopted() || self.preedit_visible {
                return;
            }
            if cursor_chars == anchor_chars
                && let Some((clean, c)) = window_surrounding(text, cursor_chars)
            {
                let word = trailing_word(&clean, c);
                if word == self.controller.display_text() {
                    self.stale_words.clear();
                } else if self.stale_words.contains(&word) {
                    debug_log!("SET_SURROUNDING ignored late echo of own edit");
                    return;
                } else {
                    self.drop_adopted_word();
                }
            } else {
                self.drop_adopted_word();
            }
        }
        if cursor_chars != anchor_chars {
            self.pending_commit_suffix = None;
            debug_log!("SET_SURROUNDING selection cursor={cursor_chars} anchor={anchor_chars}");
            self.controller.set_surrounding_utf16(Some(""), 0, 1);
            return;
        }
        let Some((clean, c_chars)) = window_surrounding(text, cursor_chars) else {
            self.pending_commit_suffix = None;
            self.controller.set_surrounding_utf16(None, 0, 0);
            return;
        };
        if let Some(suffix) = self.pending_commit_suffix.take() {
            let before_end =
                clean.char_indices().nth(c_chars as usize).map(|(i, _)| i).unwrap_or(clean.len());
            // Một số trình soạn thảo chèn U+200B ngay sau chữ vừa chốt
            let before = clean[..before_end].trim_end_matches('\u{200b}');
            if !before.ends_with(&suffix) {
                let mut chars = suffix.chars();
                let last = chars.next_back();
                let without_last = chars.as_str();
                if last.is_some_and(|c| !c.is_alphanumeric())
                    && !without_last.is_empty()
                    && before.ends_with(without_last)
                {
                    self.pending_commit_suffix = Some(suffix);
                    debug_log!(
                        "SET_SURROUNDING ignored stale pre-commit snapshot window={clean:?} cursor={c_chars}"
                    );
                    return;
                }
            }
        }
        debug_log!("SET_SURROUNDING raw_bytes={} window={clean:?} cursor={c_chars}", text.len());
        let Some(c_u16) = char_to_utf16_offset(&clean, c_chars) else {
            self.controller.set_surrounding_utf16(None, 0, 0);
            return;
        };
        self.last_surrounding_word = trailing_word(&clean, c_chars);
        self.controller.set_surrounding_utf16(Some(&clean), c_u16, c_u16);
    }

    /// Xử lý tín hiệu `SetContentType(purpose, hints)` từ IBus.
    pub fn set_content_type(&mut self, purpose: u32, _hints: u32) {
        let kind = match purpose {
            2..=4 | 9 => FieldKind::Number,
            5 => FieldKind::Url,
            6 => FieldKind::Email,
            8 => FieldKind::Password,
            10 => FieldKind::Terminal,
            _ => FieldKind::Text,
        };
        debug_log!("SET_CONTENT_TYPE purpose={purpose} -> {kind:?}");
        if kind == self.content_kind && kind == self.controller.session().field_kind() {
            return;
        }
        self.content_kind = kind;
        self.holding_eaten_backspace = false;
        self.pending_commit_suffix = None;
        let effects = self.controller.set_field_kind(kind);
        self.apply_effects(effects, 0, 0, 0);
        self.sync_output_mode();
    }

    /// Cập nhật khả năng của ứng dụng đích từ `SetCapabilities(caps)`
    /// (`IBUS_CAP_PREEDIT_TEXT = 1 << 0`, `IBUS_CAP_SURROUNDING_TEXT = 1 << 5`).
    pub fn set_capabilities(&mut self, caps: u32) {
        const IBUS_CAP_PREEDIT_TEXT: u32 = 1 << 0;
        const IBUS_CAP_SURROUNDING_TEXT: u32 = 1 << 5;
        self.supports_surrounding = (caps & IBUS_CAP_SURROUNDING_TEXT) != 0;
        // Chỉ chuyển sang OutputMode::Replace khi client tắt inline preedit NHƯNG hỗ trợ surrounding text;
        // nếu thiếu cả hai, giữ OutputMode::Preedit để ibus-daemon hiển thị cửa sổ preedit nổi.
        self.client_preedit =
            caps == 0 || (caps & IBUS_CAP_PREEDIT_TEXT) != 0 || !self.supports_surrounding;
        debug_log!(
            "SET_CAPABILITIES caps={caps:#x} preedit={} surrounding={}",
            self.client_preedit,
            self.supports_surrounding
        );
        self.sync_output_mode();
        if !self.supports_surrounding {
            self.pending_commit_suffix = None;
            if self.controller.session().is_adopted() {
                self.drop_adopted_word();
            } else {
                self.forget_surrounding();
            }
        }
    }

    /// Terminal luôn dùng Preedit vì không xoá lại được chữ đã chốt.
    fn sync_output_mode(&mut self) {
        let use_preedit = self.client_preedit || self.content_kind == FieldKind::Terminal;
        if use_preedit != self.supports_preedit {
            self.supports_preedit = use_preedit;
            let mode = if use_preedit { OutputMode::Preedit } else { OutputMode::Replace };
            self.controller.set_allow_unverified_replace(!use_preedit);
            let effects = self.controller.set_output_mode(mode);
            self.apply_effects(effects, 0, 0, 0);
            if use_preedit && self.content_kind == FieldKind::Terminal {
                self.forget_surrounding();
            }
        }
    }

    /// Trả về `true` nếu ứng dụng đích hiện tại hỗ trợ đọc/xoá surrounding text.
    pub fn supports_surrounding(&self) -> bool {
        self.supports_surrounding
    }

    /// Trả về `true` nếu ứng dụng đích hiện tại hỗ trợ hiển thị preedit.
    pub fn supports_preedit(&self) -> bool {
        self.supports_preedit
    }

    /// Trả về kiểu gõ hiện tại đang cấu hình trong engine.
    pub fn input_method(&self) -> String {
        self.controller.session().config().input_method.to_ascii_lowercase()
    }

    /// Trả về bản sao cấu hình hiện tại trong engine.
    pub fn current_config(&self) -> Config {
        self.controller.session().config().clone()
    }

    /// Phát tín hiệu đăng ký menu thuộc tính IBus (`RegisterProperties`).
    pub fn emit_register_menu(&mut self) {
        self.signals.push(IbusSignal::RegisterMenu { config: Box::new(self.current_config()) });
    }

    /// Xử lý sự kiện người dùng chọn một mục trong menu IBus (`PropertyActivate(name, state)`).
    pub fn property_activate(&mut self, name: &str, state: u32) {
        if name == "vntype.app.settings" {
            let exe = std::env::current_exe()
                .ok()
                .and_then(|p| p.parent().map(|dir| dir.join("vntype-linux-settings")))
                .filter(|p| p.is_file())
                .unwrap_or_else(|| PathBuf::from("vntype-linux-settings"));
            spawn_detached(&mut std::process::Command::new(exe));
            return;
        }

        if name == "vntype.macro.edit" {
            if let Err(_err) = ensure_macros_file(&self.macros_path) {
                debug_log!("MACRO_EDIT ensure_macros_file err={_err}");
                return;
            }
            self.macros_mtime = std::fs::metadata(&self.macros_path).and_then(|m| m.modified()).ok();
            spawn_detached(std::process::Command::new("xdg-open").arg(&self.macros_path));
            return;
        }

        // Nạp bản mới nhất để không ghi đè thay đổi từ ứng dụng cài đặt hoặc engine khác.
        let disk_mtime = std::fs::metadata(&self.config_path).and_then(|m| m.modified()).ok();
        let disk_changed = disk_mtime.is_some() && disk_mtime != self.config_mtime;
        let mut cfg =
            if disk_changed { load_config_or_default(&self.config_path) } else { self.base_config.clone() };
        let checked = state != 0;
        let mut changed = true;

        match name {
            "vntype.im.telex" if checked => cfg.input_method = "telex".into(),
            "vntype.im.vni" if checked => cfg.input_method = "vni".into(),
            "vntype.im.simple_telex" if checked => cfg.input_method = "simple_telex".into(),
            "vntype.im.viqr" if checked => cfg.input_method = "viqr".into(),
            _ if name.starts_with("vntype.charset.") && checked => {
                let key = &name["vntype.charset.".len()..];
                if matches!(
                    key,
                    "unicode"
                        | "tcvn3"
                        | "vni_windows"
                        | "viqr"
                        | "cp1258"
                        | "unicode_nfd"
                        | "utf8_literal"
                        | "ncr_decimal"
                        | "ncr_hex"
                        | "cstring_hex"
                        | "x_utf8"
                        | "viscii"
                        | "vps"
                        | "bkhcm2"
                        | "bkhcm1"
                        | "vietware_x"
                        | "vietware_full"
                ) {
                    cfg.charset = key.into();
                    cfg.unicode_form =
                        if key == "unicode_nfd" { UnicodeForm::Nfd } else { UnicodeForm::Nfc };
                } else {
                    changed = false;
                }
            }
            "vntype.tone.new" if checked => cfg.tone_style = ToneStyle::New,
            "vntype.tone.old" if checked => cfg.tone_style = ToneStyle::Old,
            "vntype.opt.spell_check" => cfg.spell_check = checked,
            "vntype.opt.w_as_u" => cfg.w_as_u = checked,
            "vntype.opt.bracket_keys" => cfg.bracket_keys = checked,
            "vntype.opt.quick_telex" => cfg.quick_telex = checked,
            "vntype.opt.allow_coda_k" => cfg.allow_coda_k = checked,
            "vntype.opt.edit_previous_word" => cfg.edit_previous_word = checked,
            "vntype.opt.auto_capitalize" => cfg.auto_capitalize = checked,
            "vntype.opt.smart_caps" => cfg.smart_caps = checked,
            "vntype.macro.enabled" => cfg.macro_enabled = checked,
            "vntype.macro.digits" => cfg.macro_digits = checked,
            _ => changed = false,
        }

        if !changed {
            return;
        }

        if let Err(err) = save_config_atomic(&self.config_path, &cfg) {
            eprintln!("vntype-ibus: không lưu được cấu hình: {err}");
        }
        self.base_config = cfg;
        let merged = typing_config(&self.base_config, &self.file_macros);
        let effects = self.controller.apply_config(merged.clone());
        self.apply_effects(effects, 0, 0, 0);
        self.config_mtime = std::fs::metadata(&self.config_path).and_then(|m| m.modified()).ok();
        if disk_changed {
            self.emit_register_menu();
        }
        self.signals
            .push(IbusSignal::UpdateMenu { changed_key: name.to_string(), config: Box::new(merged) });
    }

    /// Xử lý sự kiện nhận tiêu điểm `FocusIn()`.
    pub fn focus_in(&mut self) {
        debug_log!("FOCUS_IN");
        self.holding_eaten_backspace = false;
        self.pending_commit_suffix = None;
        self.reload_config_if_needed(false);
        let effects = self.controller.focus_changed();
        self.apply_effects(effects, 0, 0, 0);
        let effects = self.controller.set_field_kind(self.content_kind);
        self.apply_effects(effects, 0, 0, 0);
        self.forget_surrounding();
    }

    /// Xử lý sự kiện mất tiêu điểm `FocusOut()`.
    ///
    /// Do `UpdatePreeditText` dùng chế độ `IBUS_ENGINE_PREEDIT_COMMIT`, phía ứng dụng sẽ tự chốt
    /// chuỗi gạch chân khi mất tiêu điểm; ta chỉ reset bộ đệm nội bộ để tránh nhân đôi chữ.
    pub fn focus_out(&mut self) {
        debug_log!("FOCUS_OUT preedit_visible={}", self.preedit_visible);
        self.holding_eaten_backspace = false;
        self.pending_commit_suffix = None;
        if self.preedit_visible {
            self.preedit_visible = false;
            self.controller.reset();
        } else {
            let effects = self.controller.flush();
            self.apply_effects(effects, 0, 0, 0);
        }
    }

    /// Xử lý sự kiện tắt bộ gõ `Disable()` từ IBus.
    pub fn disable(&mut self) {
        debug_log!("DISABLE");
        self.holding_eaten_backspace = false;
        self.pending_commit_suffix = None;
        let effects = self.controller.flush();
        self.apply_effects(effects, 0, 0, 0);
    }

    /// Xử lý sự kiện `Reset()` từ IBus.
    ///
    /// Lưu ý: một số client gửi `Reset` ngay sau khi sửa chữ. Nếu phiên đang sửa từ đã chốt
    /// (`is_adopted()`), ta chỉ ẩn vùng gạch chân mà không xoá trạng thái từ đó.
    pub fn reset(&mut self) {
        debug_log!("RESET adopted={}", self.controller.session().is_adopted());
        self.pending_commit_suffix = None;
        if !self.controller.session().is_adopted() {
            self.controller.reset();
        }
        if self.preedit_visible {
            self.preedit_visible = false;
            self.signals.push(IbusSignal::HidePreeditText);
        }
    }

    /// Quên văn bản của ô nhập cũ để không sửa/xoá nhầm chữ ở ô mới.
    fn forget_surrounding(&mut self) {
        self.stale_words.clear();
        self.last_surrounding_word.clear();
        self.controller.set_surrounding_utf16(None, 0, 0);
    }

    fn drop_adopted_word(&mut self) {
        self.controller.reset();
        self.forget_surrounding();
    }

    fn track_stale_words(&mut self, word_before: String, effects: &[Effect]) {
        const MAX_STALE_WORDS: usize = 16;
        if !self.controller.session().is_adopted() {
            self.stale_words.clear();
            return;
        }
        for eff in effects {
            if let Effect::ReplaceText { delete_chars, .. } = eff {
                // Trạng thái giữa DeleteSurroundingText và CommitText
                let keep = word_before.chars().count().saturating_sub(*delete_chars as usize);
                self.stale_words.push_back(word_before.chars().take(keep).collect());
            }
        }
        self.stale_words.push_back(word_before);
        while self.stale_words.len() > MAX_STALE_WORDS {
            self.stale_words.pop_front();
        }
    }

    fn apply_effects(&mut self, effects: Vec<Effect>, keyval: u32, keycode: u32, state: u32) -> bool {
        let mut forward_original = false;
        let mut emitted_commit = false;
        for eff in effects {
            match eff {
                Effect::SetPreedit { text, cursor_utf16, .. } => {
                    self.preedit_visible = true;
                    self.pending_commit_suffix = None;
                    self.signals.push(IbusSignal::UpdatePreeditText { text, cursor_utf16, visible: true });
                }
                Effect::ClearPreedit => {
                    if self.preedit_visible {
                        self.preedit_visible = false;
                        self.signals.push(IbusSignal::HidePreeditText);
                    }
                }
                Effect::CommitText { text } => {
                    emitted_commit = true;
                    self.pending_commit_suffix = Self::track_commit_suffix(&text);
                    self.signals.push(IbusSignal::CommitText { text });
                }
                Effect::ReplaceText { delete_chars, insert, .. } => {
                    emitted_commit = true;
                    if delete_chars > 0 {
                        self.signals.push(IbusSignal::DeleteSurroundingText {
                            offset_chars: -(delete_chars as i32),
                            nchars: delete_chars,
                        });
                    }
                    if !insert.is_empty() {
                        self.pending_commit_suffix = Self::track_commit_suffix(&insert);
                        self.signals.push(IbusSignal::CommitText { text: insert });
                    } else {
                        self.pending_commit_suffix = None;
                    }
                }
                Effect::WaitMs { .. } => {}
                Effect::ForwardKey { raw_keycode } => {
                    let _ = raw_keycode;
                    self.pending_commit_suffix = None;
                    forward_original = true;
                }
            }
        }
        let has_system_modifier = (state & IBUS_SYSTEM_MODIFIER_MASK) != 0;
        let should_forward_sync = !has_system_modifier
            && keycode != 0
            && keyval != 0
            && forward_original
            && (emitted_commit || (keyval == 0xff08 && self.holding_eaten_backspace));
        if should_forward_sync {
            self.signals.push(IbusSignal::ForwardKeyEvent { keyval, keycode, state });
            self.signals.push(IbusSignal::ForwardKeyEvent {
                keyval,
                keycode,
                state: state | IBUS_RELEASE_MASK,
            });
            return true;
        }
        !forward_original
    }

    fn track_commit_suffix(text: &str) -> Option<String> {
        let mut chars = text.chars();
        let last = chars.next_back()?;
        if !last.is_alphanumeric() && !chars.as_str().is_empty() { Some(text.to_string()) } else { None }
    }

    fn reload_config_if_needed(&mut self, force: bool) {
        if self.controller.has_display_text() {
            return;
        }
        let now = Instant::now();
        if !force
            && let Some(prev) = self.last_reload_check
            && now.duration_since(prev) < Duration::from_secs(2)
        {
            return;
        }
        self.last_reload_check = Some(now);
        let cfg_mtime = std::fs::metadata(&self.config_path).and_then(|m| m.modified()).ok();
        let mac_mtime = std::fs::metadata(&self.macros_path).and_then(|m| m.modified()).ok();
        let mut dirty = false;
        let mut cfg_changed = false;

        if cfg_mtime != self.config_mtime {
            self.config_mtime = cfg_mtime;
            self.base_config = load_config_or_default(&self.config_path);
            dirty = true;
            cfg_changed = true;
        }
        if mac_mtime != self.macros_mtime {
            self.macros_mtime = mac_mtime;
            self.file_macros = load_macros_file(&self.macros_path);
            dirty = true;
        }

        if dirty {
            let merged = typing_config(&self.base_config, &self.file_macros);
            let effects = self.controller.apply_config(merged);
            self.apply_effects(effects, 0, 0, 0);
            if cfg_changed {
                self.emit_register_menu();
            }
        }
    }
}

/// Chạy chương trình con và thu dọn khi nó kết thúc để không để lại tiến trình zombie.
fn spawn_detached(cmd: &mut std::process::Command) {
    match cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() {
        Ok(mut child) => {
            std::thread::spawn(move || {
                let _ = child.wait();
            });
        }
        Err(err) => eprintln!("vntype-ibus: không chạy được chương trình: {err}"),
    }
}

/// Từ (chữ cái và dấu kết hợp) nằm ngay trước con trỏ.
fn trailing_word(text: &str, cursor_chars: u32) -> String {
    let before: Vec<char> = text.chars().take(cursor_chars as usize).collect();
    let is_word = |c: &char| c.is_alphabetic() || ('\u{300}'..='\u{36f}').contains(c);
    let len = before.iter().rev().take_while(|c| is_word(c)).count();
    before[before.len() - len..].iter().collect()
}

const MAX_SURROUNDING_BEFORE_CHARS: usize = 128;

/// Cắt cửa sổ quanh con trỏ: tối đa [`MAX_SURROUNDING_BEFORE_CHARS`] ký tự trước và một ký tự sau.
///
/// Giữ nguyên `U+200B`: `DeleteSurroundingText` đếm theo văn bản thật của ứng dụng, nên bỏ ký tự này
/// sẽ làm xoá lệch. Nó không phải chữ cái nên đóng vai trò ranh giới từ.
fn window_surrounding(text: &str, cursor_chars: u32) -> Option<(String, u32)> {
    let cursor = cursor_chars as usize;
    let start = cursor.saturating_sub(MAX_SURROUNDING_BEFORE_CHARS);
    let start_byte = text.char_indices().map(|(i, _)| i).chain([text.len()]).nth(start)?;
    let tail = &text[start_byte..];
    let before = cursor - start;
    if tail.chars().take(before).count() < before {
        return None;
    }
    Some((tail.chars().take(before + 1).collect(), before as u32))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ibus_rust_service_types_vietnamese() {
        let mut svc = IbusEngineService::new(PathBuf::from("/nonexistent/config.json"));
        for b in b"tieengs" {
            assert!(svc.process_key_event(*b as u32, 0, 0));
        }
        let signals = svc.drain_signals();
        assert!(
            signals
                .iter()
                .any(|s| matches!(s, IbusSignal::UpdatePreeditText { text, .. } if text == "tiếng"))
        );

        assert!(svc.process_key_event(b' ' as u32, 0, 0));
        let commit_signals = svc.drain_signals();
        assert!(
            commit_signals.iter().any(|s| matches!(s, IbusSignal::CommitText { text } if text == "tiếng "))
        );
    }

    #[test]
    fn ibus_surrounding_password_and_focus() {
        let mut svc = IbusEngineService::new(PathBuf::from("/nonexistent/config.json"));
        svc.focus_in();
        svc.set_surrounding_text("tiêng", 5, 5);
        assert!(svc.process_key_event(b's' as u32, 0, 0));
        let sigs = svc.drain_signals();
        assert!(sigs.iter().any(|s| matches!(s, IbusSignal::DeleteSurroundingText { nchars: 3, .. })));
        assert!(sigs.iter().any(|s| matches!(s, IbusSignal::CommitText { text } if text == "ếng")));

        // Reset khi đang adopted không xoá trạng thái từ đang sửa và không phát HidePreeditText thừa khi chưa có preedit
        svc.reset();
        assert!(svc.drain_signals().is_empty());
        assert!(svc.controller.session().is_adopted());

        // Khi Backspace xoá 1 ký tự cuối trên từ đã adopt ("tiếng" -> "tiến"), cho phép PassThrough (handled=false)
        // để app tự xoá ở tốc độ gốc mà vẫn theo dõi ngầm trạng thái adopted
        assert!(!svc.process_key_event(0xff08, 14, 0));
        assert!(svc.drain_signals().is_empty());
        assert!(svc.controller.session().is_adopted());
        assert_eq!(svc.controller.display_text(), "tiến");
        // Sửa tiếp dấu trên "tiến" + 'f' -> "tiền" vẫn hoạt động trơn tru nhờ surrounding tự đồng bộ
        assert!(svc.process_key_event(b'f' as u32, 33, 0));
        assert_eq!(
            svc.drain_signals(),
            vec![
                IbusSignal::DeleteSurroundingText { offset_chars: -2, nchars: 2 },
                IbusSignal::CommitText { text: "ền".into() },
            ]
        );
        // Nhấn giữ Backspace xoá tiếp "tiền" -> mọi nhịp đều PassThrough (handled=false, không phát signal thừa)
        for _ in 0..5 {
            assert!(!svc.process_key_event(0xff08, 14, 0));
            assert!(svc.drain_signals().is_empty());
        }

        // Chuyển sang ô mật khẩu -> pass phím qua
        svc.set_content_type(8, 0);
        let _ = svc.drain_signals();
        assert!(!svc.process_key_event(b'a' as u32, 30, 0));

        svc.focus_out();
    }

    #[test]
    fn held_backspace_forwards_synthetic_repeats_after_word_cleared() {
        let mut svc = IbusEngineService::new(PathBuf::from("/nonexistent/config.json"));
        for b in b"ba" {
            assert!(svc.process_key_event(*b as u32, 0, 0));
        }
        let _ = svc.drain_signals();

        // Xoá hết từ đang gõ bằng giữ phím Backspace (keycode = 14)
        assert!(svc.process_key_event(0xff08, 14, 0));
        assert!(svc.process_key_event(0xff08, 14, 0));
        let _ = svc.drain_signals();

        // Lần lặp tiếp theo khi từ đã trống phải phát ForwardKeyEvent để tránh kẹt auto-repeat
        assert!(svc.process_key_event(0xff08, 14, 0));
        let sigs = svc.drain_signals();
        assert_eq!(
            sigs,
            vec![
                IbusSignal::ForwardKeyEvent { keyval: 0xff08, keycode: 14, state: 0 },
                IbusSignal::ForwardKeyEvent { keyval: 0xff08, keycode: 14, state: IBUS_RELEASE_MASK },
            ]
        );

        // Nhả phím Backspace -> lần nhấn mới trả về false để app tự xử lý bình thường
        assert!(!svc.process_key_event(0xff08, 14, IBUS_RELEASE_MASK));
        assert!(!svc.process_key_event(0xff08, 14, 0));
    }

    #[test]
    fn property_activate_updates_method_charset_options_and_ignores_alt_comma() {
        let tmp = std::env::temp_dir().join(format!("vntype_ibus_prop_{}.json", std::process::id()));
        let mut svc = IbusEngineService::new(tmp.clone());

        // Alt+, và Alt+Z không còn bật/tắt chế độ trong vntype-ibus mà đi thẳng qua ứng dụng
        assert!(!svc.process_key_event(b',' as u32, 0, crate::keymap::IBUS_MOD1_MASK));
        assert!(!svc.process_key_event(b'z' as u32, 0, crate::keymap::IBUS_MOD1_MASK));
        assert!(svc.drain_signals().is_empty());

        // Tổ hợp hệ thống (Super/Mod4+a, Ctrl+c) phải trả về false để OS/app xử lý trực tiếp
        assert!(!svc.process_key_event(b'a' as u32, 30, crate::keymap::IBUS_MOD4_MASK));
        assert!(svc.drain_signals().is_empty());

        assert!(svc.process_key_event(b't' as u32, 20, 0));
        let _ = svc.drain_signals();
        assert!(!svc.process_key_event(b'c' as u32, 46, crate::keymap::IBUS_CONTROL_MASK));
        assert_eq!(
            svc.drain_signals(),
            vec![IbusSignal::CommitText { text: "t".into() }, IbusSignal::HidePreeditText]
        );

        // Alt+, và Alt+Z khi đang có preedit phải flush preedit trước khi trả về false
        assert!(svc.process_key_event(b'b' as u32, 48, 0));
        assert!(svc.process_key_event(b'a' as u32, 30, 0));
        let _ = svc.drain_signals();
        assert!(!svc.process_key_event(b'z' as u32, 44, crate::keymap::IBUS_MOD1_MASK));
        assert_eq!(
            svc.drain_signals(),
            vec![IbusSignal::CommitText { text: "ba".into() }, IbusSignal::HidePreeditText]
        );

        // Numpad (KP_5 = 0xffb5) khi đang có preedit phải commit từ kèm số đúng thứ tự
        assert!(svc.process_key_event(b't' as u32, 20, 0));
        let _ = svc.drain_signals();
        assert!(svc.process_key_event(0xffb5, 76, 0));
        assert_eq!(
            svc.drain_signals(),
            vec![IbusSignal::CommitText { text: "t5".into() }, IbusSignal::HidePreeditText]
        );

        // SetCapabilities không hỗ trợ surrounding -> bỏ qua SetSurroundingText; Disable -> flush preedit
        svc.set_capabilities(1);
        assert!(!svc.supports_surrounding());
        svc.set_surrounding_text("tiêng", 5, 5);
        assert!(svc.process_key_event(b's' as u32, 31, 0));
        assert_eq!(
            svc.drain_signals(),
            vec![IbusSignal::UpdatePreeditText { text: "s".into(), cursor_utf16: 1, visible: true }]
        );
        svc.disable();
        assert_eq!(
            svc.drain_signals(),
            vec![IbusSignal::CommitText { text: "s".into() }, IbusSignal::HidePreeditText]
        );

        // FocusOut khi đang có preedit (mode IBUS_ENGINE_PREEDIT_COMMIT) chỉ reset nội bộ, không phát CommitText trùng
        assert!(svc.process_key_event(b'a' as u32, 30, 0));
        let _ = svc.drain_signals();
        svc.focus_out();
        assert!(svc.drain_signals().is_empty());

        // SetCapabilities không hỗ trợ preedit (chỉ hỗ trợ surrounding) -> chuyển sang chế độ Replace
        svc.set_capabilities(1 << 5);
        assert!(!svc.supports_preedit());
        assert!(svc.supports_surrounding());

        // SetCapabilities thiếu cả preedit lẫn surrounding (vd: chỉ có IBUS_CAP_FOCUS = 1 << 3)
        // -> giữ OutputMode::Preedit để ibus-daemon hiển thị cửa sổ preedit nổi
        svc.set_capabilities(1 << 3);
        assert!(svc.supports_preedit());
        assert!(!svc.supports_surrounding());

        svc.property_activate("vntype.im.vni", 1);
        svc.property_activate("vntype.charset.tcvn3", 1);
        svc.property_activate("vntype.tone.old", 1);
        svc.property_activate("vntype.opt.w_as_u", 1);
        svc.property_activate("vntype.macro.enabled", 0);

        let cfg = svc.current_config();
        assert_eq!(cfg.input_method, "vni");
        assert_eq!(cfg.charset, "tcvn3");
        assert_eq!(cfg.unicode_form, UnicodeForm::Nfc);
        assert_eq!(cfg.tone_style, ToneStyle::Old);
        assert!(cfg.w_as_u);
        assert!(!cfg.macro_enabled);

        svc.property_activate("vntype.charset.unicode_nfd", 1);
        assert_eq!(svc.current_config().unicode_form, UnicodeForm::Nfd);
        assert!(svc.drain_signals().iter().any(|s| matches!(s, IbusSignal::UpdateMenu { .. })));

        let _ = std::fs::remove_file(tmp);
    }

    #[test]
    fn commit_before_forwarded_enter_preserves_fifo_order() {
        let mut svc = IbusEngineService::new(PathBuf::from("/nonexistent/config.json"));
        for b in b"lawngj" {
            assert!(svc.process_key_event(*b as u32, 0, 0));
        }
        let _ = svc.drain_signals();

        // Nhấn Enter (0xff0d, keycode 36) khi đang có preedit "lặng":
        // phải CommitText + HidePreeditText trước rồi mới ForwardKeyEvent và trả về true.
        assert!(svc.process_key_event(0xff0d, 36, 0));
        let sigs = svc.drain_signals();
        assert_eq!(
            sigs,
            vec![
                IbusSignal::CommitText { text: "lặng".into() },
                IbusSignal::HidePreeditText,
                IbusSignal::ForwardKeyEvent { keyval: 0xff0d, keycode: 36, state: 0 },
                IbusSignal::ForwardKeyEvent { keyval: 0xff0d, keycode: 36, state: IBUS_RELEASE_MASK },
            ]
        );
    }

    #[test]
    fn selecting_engine_always_types_vietnamese() {
        let dir = std::env::temp_dir().join(format!("vntype_ibus_always_vi_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.json");
        std::fs::write(&path, r#"{"default_vietnamese":false}"#).unwrap();
        let mut svc = IbusEngineService::new(path.clone());
        svc.focus_in();
        assert!(svc.process_key_event(u32::from(b'a'), 38, 0));
        // Lưu từ menu không đổi lựa chọn của nền tảng khác
        svc.property_activate("vntype.opt.smart_caps", 1);
        assert!(svc.process_key_event(u32::from(b'a'), 38, 0));
        let saved = load_config_or_default(&path);
        assert!(saved.smart_caps && !saved.default_vietnamese);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn macros_txt_loads_reloads_and_does_not_pollute_config_json() {
        let dir = std::env::temp_dir().join(format!("vntype_ibus_macros_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let cfg_path = dir.join("config.json");
        let macros_path = dir.join("macros.txt");

        std::fs::write(&macros_path, "ko=không\n").unwrap();
        let mut svc = IbusEngineService::new(cfg_path.clone());
        assert_eq!(svc.current_config().macros.get("ko").map(String::as_str), Some("không"));

        // Bật/tắt một tuỳ chọn trên menu không được ghi đè macros từ macros.txt vào config.json
        svc.property_activate("vntype.opt.w_as_u", 1);
        let saved_cfg = load_config_or_default(&cfg_path);
        assert!(saved_cfg.macros.is_empty());

        // Mô phỏng cập nhật macros.txt (lùi mtime trước rồi ghi mới để tránh trùng timestamp trên FS nhanh)
        let _ = svc.drain_signals();
        std::thread::sleep(std::time::Duration::from_millis(20));
        std::fs::write(&macros_path, "dc=được\n").unwrap();
        svc.macros_mtime = None;
        svc.reload_config_if_needed(true);
        assert!(!svc.drain_signals().iter().any(|s| matches!(s, IbusSignal::RegisterMenu { .. })));

        // Mô phỏng vntype-linux-settings ghi mới config.json -> phải phát RegisterMenu để đồng bộ Top Bar
        let mut ext_cfg = saved_cfg;
        ext_cfg.input_method = "vni".into();
        save_config_atomic(&cfg_path, &ext_cfg).unwrap();
        svc.config_mtime = None;
        svc.reload_config_if_needed(true);
        assert_eq!(svc.input_method(), "vni");
        assert!(svc.drain_signals().iter().any(|s| matches!(s, IbusSignal::RegisterMenu { .. })));
        assert_eq!(svc.current_config().macros.get("dc").map(String::as_str), Some("được"));
        assert!(!svc.current_config().macros.contains_key("ko"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn set_surrounding_ignores_active_preedit_echo() {
        let mut svc = IbusEngineService::new(PathBuf::from("/nonexistent/config.json"));
        svc.set_surrounding_text("gõ \u{200b}\n", 4, 4);
        svc.set_surrounding_text("\u{200b}tiêng", 6, 6);
        assert!(svc.process_key_event(b's' as u32, 0, 0));
        let sigs = svc.drain_signals();
        assert!(sigs.iter().any(|s| matches!(s, IbusSignal::CommitText { text } if text == "ếng")));

        // Khi đang có preedit dở dang, SetSurroundingText trễ từ app không được làm hỏng trạng thái
        svc.process_key_event(b' ' as u32, 0, 0);
        let _ = svc.drain_signals();
        assert!(svc.process_key_event(b't' as u32, 0, 0));
        svc.set_surrounding_text("rác ", 4, 4);
        assert!(svc.process_key_event(b'i' as u32, 0, 0));
        let sigs2 = svc.drain_signals();
        assert!(
            sigs2.iter().any(|s| matches!(s, IbusSignal::UpdatePreeditText { text, .. } if text == "ti"))
        );

        // Văn bản surrounding rất dài (10.000+ ký tự) được cắt cửa sổ gọn quanh con trỏ vẫn adopt đúng
        svc.process_key_event(b' ' as u32, 0, 0);
        let _ = svc.drain_signals();
        let long_text = format!("{} tiêng{}", "a ".repeat(5000), " xyz".repeat(100));
        let cursor = ("a ".repeat(5000) + " tiêng").chars().count() as u32;
        svc.set_surrounding_text(&long_text, cursor, cursor);
        assert!(svc.process_key_event(b's' as u32, 0, 0));
        let sigs3 = svc.drain_signals();
        assert!(sigs3.iter().any(|s| matches!(s, IbusSignal::CommitText { text } if text == "ếng")));
    }

    #[test]
    fn set_surrounding_ignores_stale_echo_missing_committed_space() {
        let mut svc = IbusEngineService::new(PathBuf::from("/nonexistent/config.json"));
        for b in b"Taij " {
            assert!(svc.process_key_event(*b as u32, 0, 0));
        }
        let sigs1 = svc.drain_signals();
        assert!(sigs1.iter().any(|s| matches!(s, IbusSignal::CommitText { text } if text == "Tại ")));

        // Client phát SetSurroundingText trễ (thiếu dấu cách vừa commit và còn kèm ZWSP)
        svc.set_surrounding_text("Tại\u{200b}", 3, 3);

        for b in b"sao " {
            assert!(svc.process_key_event(*b as u32, 0, 0));
        }
        let sigs2 = svc.drain_signals();
        assert!(!svc.controller.session().is_adopted());
        assert!(!sigs2.iter().any(|s| matches!(s, IbusSignal::DeleteSurroundingText { .. })));
        assert!(sigs2.iter().any(|s| matches!(s, IbusSignal::CommitText { text } if text == "sao ")));
    }

    /// Gõ `s` sau `before` (con trỏ ở cuối) và trả về văn bản còn lại trong ứng dụng.
    fn type_s_after(before: &str) -> String {
        let mut svc = new_svc();
        let n = before.chars().count() as u32;
        svc.set_surrounding_text(before, n, n);
        assert!(svc.process_key_event(b's' as u32, 31, 0));
        let mut screen = before.to_string();
        let mut preedit = String::new();
        for sig in svc.drain_signals() {
            match sig {
                IbusSignal::DeleteSurroundingText { nchars, .. } => {
                    for _ in 0..nchars {
                        screen.pop();
                    }
                }
                IbusSignal::CommitText { text } => screen.push_str(&text),
                IbusSignal::UpdatePreeditText { text, .. } => preedit = text,
                _ => {}
            }
        }
        screen + &preedit
    }

    #[test]
    fn zero_width_space_never_corrupts_text() {
        assert_eq!(type_s_after("tiêng"), "tiếng");
        assert_eq!(type_s_after("\u{200b}tiêng"), "\u{200b}tiếng");
        assert_eq!(type_s_after("tiêng\u{200b}"), "tiêng\u{200b}s");
        assert_eq!(type_s_after("ti\u{200b}êng"), "ti\u{200b}ếng");
    }

    fn new_svc() -> IbusEngineService {
        IbusEngineService::new(PathBuf::from("/nonexistent/config.json"))
    }

    fn has_delete(sigs: &[IbusSignal]) -> bool {
        sigs.iter().any(|s| matches!(s, IbusSignal::DeleteSurroundingText { .. }))
    }

    #[test]
    fn moving_cursor_away_from_adopted_word_does_not_delete_other_text() {
        let mut svc = new_svc();
        svc.set_surrounding_text("xin tiêng", 9, 9);
        assert!(svc.process_key_event(b's' as u32, 31, 0));
        svc.set_surrounding_text("xin tiếng", 9, 9);
        let _ = svc.drain_signals();
        // Người dùng bấm chuột về đầu ô: "|xin tiếng"
        svc.reset();
        svc.set_surrounding_text("xin tiếng", 0, 0);
        let _ = svc.process_key_event(b'f' as u32, 33, 0);
        assert!(!has_delete(&svc.drain_signals()));
    }

    #[test]
    fn late_echo_of_own_edit_keeps_adopted_word() {
        let mut svc = new_svc();
        svc.set_surrounding_text("tiêng", 5, 5);
        let _ = svc.process_key_event(0xffe1, 42, 0); // Shift không được làm mất từ đang theo dõi
        assert!(svc.process_key_event(b's' as u32, 31, 0));
        let _ = svc.drain_signals();
        // Ảnh chụp trễ: trước khi sửa, và giữa Delete/Commit
        svc.set_surrounding_text("tiêng", 5, 5);
        svc.set_surrounding_text("ti", 2, 2);
        assert!(svc.process_key_event(b'f' as u32, 33, 0));
        assert!(svc.drain_signals().contains(&IbusSignal::CommitText { text: "ềng".into() }));
    }

    #[test]
    fn focus_change_discards_surrounding_of_previous_field() {
        let mut svc = new_svc();
        svc.focus_in();
        svc.set_surrounding_text("tiêng", 5, 5);
        svc.focus_out();
        svc.focus_in();
        let _ = svc.drain_signals();
        let _ = svc.process_key_event(b's' as u32, 31, 0);
        assert!(!has_delete(&svc.drain_signals()));
    }

    #[test]
    fn menu_change_keeps_external_config_edits() {
        let dir = std::env::temp_dir().join(format!("vntype_ibus_lost_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.json");
        let mut svc = IbusEngineService::new(path.clone());
        svc.reload_config_if_needed(true);
        let ext = Config { input_method: "vni".into(), ..Config::default() };
        save_config_atomic(&path, &ext).unwrap();
        svc.property_activate("vntype.opt.w_as_u", 1);
        assert_eq!(load_config_or_default(&path).input_method, "vni");
        assert_eq!(svc.input_method(), "vni");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn function_key_commits_open_preedit() {
        for keyval in [0xffbe, 0xfe20, 0x01b1] {
            let mut svc = new_svc();
            assert!(svc.process_key_event(b'a' as u32, 30, 0));
            let _ = svc.drain_signals();
            let _ = svc.process_key_event(keyval, 67, 0);
            let sigs = svc.drain_signals();
            assert_eq!(sigs.first(), Some(&IbusSignal::CommitText { text: "a".into() }), "{keyval:#x}");
        }
    }

    /// Gõ `keys`, rồi nhấn/nhả Backspace `n` lần trên app mô phỏng; trả về chữ còn lại sau mỗi lần.
    fn type_then_backspace(
        svc: &mut IbusEngineService,
        keys: &str,
        n: usize,
        surrounding: bool,
    ) -> Vec<String> {
        let mut screen = String::new();
        let mut press = |svc: &mut IbusEngineService, keyval: u32| {
            let handled = svc.process_key_event(keyval, 14, 0);
            for sig in svc.drain_signals() {
                match sig {
                    IbusSignal::CommitText { text } => screen.push_str(&text),
                    IbusSignal::DeleteSurroundingText { nchars, .. } => {
                        assert!(surrounding, "client không hỗ trợ surrounding");
                        for _ in 0..nchars {
                            screen.pop();
                        }
                    }
                    IbusSignal::ForwardKeyEvent { state: 0, .. } => {
                        screen.pop();
                    }
                    _ => {}
                }
            }
            if !handled {
                match keyval {
                    0xff08 => {
                        screen.pop();
                    }
                    _ => screen.extend(char::from_u32(keyval)),
                }
            }
            let _ = svc.process_key_event(keyval, 14, IBUS_RELEASE_MASK);
            if surrounding {
                let c = screen.chars().count() as u32;
                svc.set_surrounding_text(&screen, c, c);
            }
            screen.clone()
        };
        for ch in keys.chars() {
            press(svc, ch as u32);
        }
        (0..n).map(|_| press(svc, 0xff08)).collect()
    }

    #[test]
    fn escaped_word_deletes_cleanly_after_space() {
        for surrounding in [true, false] {
            let mut svc = new_svc();
            if surrounding {
                svc.set_surrounding_text("", 0, 0);
            } else {
                svc.set_capabilities(1);
            }
            let got = type_then_backspace(&mut svc, "exxit ", 5, surrounding);
            assert_eq!(got, ["exit", "exi", "ex", "e", ""], "surrounding={surrounding}");
        }
    }

    #[test]
    fn backspace_after_space_never_deletes_or_duplicates() {
        for with_caps in [true, false] {
            // with_caps: client khai báo hỗ trợ nhưng chưa từng gửi SetSurroundingText
            let mut svc = new_svc();
            svc.set_capabilities(if with_caps { 1 | 1 << 5 } else { 1 });
            let got = type_then_backspace(&mut svc, "tieengs ", 6, false);
            assert_eq!(got, ["tiếng", "tiến", "tiế", "ti", "t", ""], "with_caps={with_caps}");
            let mut svc = new_svc();
            svc.set_capabilities(if with_caps { 1 | 1 << 5 } else { 1 });
            type_then_backspace(&mut svc, "tieeng ", 1, false);
            svc.process_key_event(b's' as u32, 31, 0);
            assert!(!has_delete(&svc.drain_signals()));
        }
    }

    #[test]
    fn losing_surrounding_capability_drops_adopted_word() {
        let mut svc = new_svc();
        svc.set_surrounding_text("tiêng", 5, 5);
        assert!(svc.process_key_event(b's' as u32, 31, 0));
        let _ = svc.drain_signals();
        svc.set_capabilities(1);
        assert!(!svc.controller.session().is_adopted());
        let _ = svc.process_key_event(b'f' as u32, 33, 0);
        assert!(!has_delete(&svc.drain_signals()));
    }

    #[test]
    fn terminal_content_type_is_safe_and_survives_refocus() {
        let mut svc = new_svc();
        svc.set_content_type(10, 0);
        svc.focus_out();
        svc.focus_in();
        assert_eq!(svc.controller.session().field_kind(), FieldKind::Terminal);

        // Surrounding giả không được gây xoá chữ
        svc.set_surrounding_text("tiêng", 5, 5);
        assert!(svc.process_key_event(b's' as u32, 31, 0));
        assert!(!has_delete(&svc.drain_signals()));

        // ContentType lặp lại không chốt từ dở dang
        svc.set_content_type(10, 0);
        assert!(svc.drain_signals().is_empty());

        // Escape: chốt chữ đang thấy rồi tới chương trình
        assert!(svc.process_key_event(0xff1b, 1, 0));
        let sigs = svc.drain_signals();
        assert_eq!(sigs[0], IbusSignal::CommitText { text: "s".into() });
        assert!(sigs.contains(&IbusSignal::ForwardKeyEvent { keyval: 0xff1b, keycode: 1, state: 0 }));

        // Thiếu preedit vẫn không chuyển sang Replace trong terminal; rời terminal thì có
        svc.set_capabilities(1 << 5);
        assert!(svc.supports_preedit());
        svc.set_content_type(0, 0);
        assert!(!svc.supports_preedit());
    }

    #[test]
    fn password_field_survives_refocus() {
        let mut svc = new_svc();
        svc.set_content_type(8, 0);
        svc.focus_out();
        svc.focus_in();
        assert!(!svc.process_key_event(b'a' as u32, 30, 0));
    }
}
