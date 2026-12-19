//! Lược đồ dữ liệu cấu hình [`Config`].

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use vntype_syllable::ToneStyle;

/// Phiên bản lược đồ cấu hình hiện hành.
pub const CONFIG_SCHEMA_VERSION: u32 = 1;

fn default_schema_version() -> u32 {
    CONFIG_SCHEMA_VERSION
}

/// Chế độ xuất chữ từ bộ gõ sang ứng dụng đích.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OutputMode {
    /// Hiển thị vùng văn bản gạch chân tạm thời (TSF, IMK, Fcitx5, IBus, Wayland).
    Preedit,
    /// Chốt trực tiếp và dùng lệnh xoá lùi khi cần sửa dấu.
    Replace,
}

fn default_charset() -> String {
    "unicode".into()
}

/// Phím tắt chuyển nhanh chế độ gõ Tiếng Việt / Tiếng Anh.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SwitchKey {
    /// Tổ hợp phím `Ctrl + Shift` (mặc định).
    #[default]
    CtrlShift,
    /// Tổ hợp phím `Alt + ,` (tương thích cấu hình cũ).
    AltComma,
    /// Tổ hợp phím `Alt + Z`.
    AltZ,
}

/// Dạng tổ hợp Unicode tại đầu ra của bộ gõ.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum UnicodeForm {
    /// Dạng dựng sẵn (Normalization Form C).
    #[default]
    Nfc,
    /// Dạng tổ hợp (Normalization Form D).
    Nfd,
}

/// Cấu trúc cấu hình tổng thể của VNType.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Phương pháp gõ: `"telex"`, `"simple_telex"`, `"vni"`, hoặc `"viqr"`.
    pub input_method: String,
    /// Quy tắc đặt dấu thanh cũ hoặc mới.
    pub tone_style: ToneStyle,
    /// Bật kiểm tra chính tả tiếng Việt.
    pub spell_check: bool,
    /// Cho phép gõ tự do (không chặn đặt dấu khi từ chưa hợp lệ).
    pub free_typing: bool,
    /// Tự động khôi phục phím thô với từ sai chính tả.
    pub auto_restore_keys: bool,
    /// Luôn dùng clipboard để dán ký tự Unicode trên Windows.
    pub always_use_clipboard_unicode: bool,
    /// Hiện thông báo phản hồi khi chuyển trạng thái gõ.
    pub show_feedback_notification: bool,
    /// Phát âm thanh chuông khi chuyển ngôn ngữ Việt / Anh.
    pub beep_on_switch: bool,
    /// Tự động mở hộp thoại cài đặt khi khởi động.
    pub show_dialog_on_startup: bool,
    /// Hiển thị giao diện tiếng Việt (tắt để dùng tiếng Anh).
    pub vietnamese_interface: bool,
    /// Cho phép `w` đứng riêng biến thành `ư`.
    pub w_as_u: bool,
    /// Cho phép phím `[` và `]` biến thành `ơ` và `ư`.
    pub bracket_keys: bool,
    /// Bật gõ tắt phụ âm đầu.
    pub quick_telex: bool,
    /// Cho phép phụ âm cuối `k` cho tên riêng.
    pub allow_coda_k: bool,
    /// Bật tính năng gõ tắt (macro).
    pub macro_enabled: bool,
    /// Cho phép chữ số nằm trong từ gõ tắt.
    pub macro_digits: bool,
    /// Bảng ánh xạ từ viết tắt sang chuỗi mở rộng.
    pub macros: HashMap<String, String>,
    /// Tự động viết hoa chữ cái đầu câu.
    pub auto_capitalize: bool,
    /// Trạng thái bật/tắt tiếng Việt, dùng chung cho mọi ứng dụng.
    pub default_vietnamese: bool,
    /// Cho phép nạp lại từ vừa gõ trước con trỏ để sửa dấu.
    pub edit_previous_word: bool,
    /// Giữ nguyên từ có 2 chữ cái đầu viết hoa liên tiếp.
    pub smart_caps: bool,
    /// Dạng chuẩn hoá Unicode tại đầu ra.
    pub unicode_form: UnicodeForm,
    /// Bảng mã đầu ra (`"unicode"`, `"tcvn3"`, `"vni_windows"`, `"viqr"`, ...).
    #[serde(default = "default_charset")]
    pub charset: String,
    /// Phím tắt chuyển đổi chế độ Việt / Anh.
    pub switch_key: SwitchKey,
    /// Phiên bản lược đồ cấu hình.
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            input_method: "telex".into(),
            tone_style: ToneStyle::New,
            spell_check: true,
            free_typing: false,
            auto_restore_keys: true,
            always_use_clipboard_unicode: false,
            show_feedback_notification: false,
            beep_on_switch: false,
            show_dialog_on_startup: false,
            vietnamese_interface: true,
            w_as_u: false,
            bracket_keys: false,
            quick_telex: false,
            allow_coda_k: false,
            macro_enabled: true,
            macro_digits: false,
            macros: HashMap::new(),
            auto_capitalize: false,
            default_vietnamese: true,
            edit_previous_word: true,
            smart_caps: false,
            unicode_form: UnicodeForm::Nfc,
            charset: default_charset(),
            switch_key: SwitchKey::CtrlShift,
            schema_version: CONFIG_SCHEMA_VERSION,
        }
    }
}

impl Config {
    /// Trộn một mảnh JSON cấu hình (partial JSON patch) lên trên cấu hình hiện tại.
    ///
    /// Trả về `None` nếu chuỗi JSON đầu vào không hợp lệ.
    ///
    /// # Examples
    ///
    /// ```
    /// use vntype_config::{Config, ToneStyle};
    ///
    /// let patched = Config::default().apply_json_patch(r#"{"tone_style": "old"}"#).unwrap();
    /// assert_eq!(patched.tone_style, ToneStyle::Old);
    /// ```
    pub fn apply_json_patch(&self, patch: &str) -> Option<Config> {
        let mut base = match serde_json::to_value(self) {
            Ok(serde_json::Value::Object(m)) => m,
            _ => return None,
        };
        let patch: HashMap<String, serde_json::Value> = serde_json::from_str(patch).ok()?;
        for (k, v) in patch {
            base.insert(k, v);
        }
        serde_json::from_value(serde_json::Value::Object(base)).ok()
    }

    /// Như [`Config::apply_json_patch`], nhưng bỏ qua riêng từng khoá có giá trị sai thay vì từ chối tất cả.
    pub fn apply_json_patch_lenient(&self, patch: &str) -> Result<Config, serde_json::Error> {
        let patch: serde_json::Map<String, serde_json::Value> = serde_json::from_str(patch)?;
        let mut cfg = self.clone();
        for (k, v) in patch {
            let one = serde_json::Value::Object([(k, v)].into_iter().collect());
            if let Some(next) = cfg.apply_json_patch(&one.to_string()) {
                cfg = next;
            }
        }
        Ok(cfg)
    }

    /// Đọc cấu hình từ chuỗi JSON; khoá có giá trị sai nhận giá trị mặc định, các khoá khác giữ nguyên.
    ///
    /// Chỉ trả về lỗi khi chuỗi không phải một đối tượng JSON.
    pub fn from_json_lenient(text: &str) -> Result<Config, serde_json::Error> {
        // Đọc thành đối tượng trước: serde chấp nhận cả mảng `[]` cho kiểu cấu trúc
        let map: serde_json::Map<String, serde_json::Value> = serde_json::from_str(text)?;
        serde_json::from_value(serde_json::Value::Object(map))
            .or_else(|_| Config::default().apply_json_patch_lenient(text))
    }

    /// Trả về bản sao có thêm các quy tắc gõ tắt đọc từ `macros.txt`.
    pub fn with_file_macros(&self, file_macros: &HashMap<String, String>) -> Config {
        let mut merged = self.clone();
        merged.macros.extend(file_macros.iter().map(|(k, v)| (k.clone(), v.clone())));
        merged
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn removed_options_in_old_config_are_ignored() {
        let cfg: Config = serde_json::from_str(
            r#"{"input_method":"vni","macro_undo":true,"macro_in_off_mode":true,"per_app_mode":true,"excluded_apps":["kitty"],"app_modes":{"gedit":false},
                "restore_after_space":false,
                "app_profiles":{"gedit":{"restore_after_space":true,"spell_check":false}}}"#,
        )
        .unwrap();
        assert_eq!(cfg.input_method, "vni");
        let patched = cfg.apply_json_patch(r#"{"app_profiles":{"vscode":{"wait_ack":true}}}"#).unwrap();
        assert_eq!(patched, cfg);
    }

    #[test]
    fn one_bad_value_does_not_discard_the_rest() {
        let cfg = Config::from_json_lenient(
            r#"{"input_method":"vni","smart_caps":true,"switch_key":"ctrl_space","macros":{"ko":"không"}}"#,
        )
        .unwrap();
        assert_eq!(cfg.input_method, "vni");
        assert!(cfg.smart_caps);
        assert_eq!(cfg.switch_key, SwitchKey::CtrlShift);
        assert_eq!(cfg.macros.len(), 1);
        assert!(Config::from_json_lenient("{hỏng").is_err());
        assert!(Config::from_json_lenient("[]").is_err());
    }

    #[test]
    fn apply_json_patch_valid_and_invalid() {
        let cfg = Config::default();
        let patched = cfg.apply_json_patch(r#"{"input_method": "vni", "spell_check": false}"#).unwrap();
        assert_eq!(patched.input_method, "vni");
        assert!(!patched.spell_check);
        assert!(cfg.apply_json_patch("{invalid").is_none());
    }
}
