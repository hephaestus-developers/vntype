//! Quản lý lược đồ cấu hình và lưu tệp nguyên tử (`vntype-config`).

pub mod atomic_save;
pub mod loader;
pub mod macros;
pub mod paths;
pub mod schema;

pub use atomic_save::{ConfigError, save_config_atomic};
pub use loader::{fingerprint_bytes, load_config_file, load_config_or_default, load_config_with_macros};
pub use macros::{DEFAULT_MACROS_TEMPLATE, ensure_macros_file, load_macros_file, parse_macros_text};
pub use paths::{
    default_config_dir, default_config_path, default_macros_path, default_user_words_path,
    macros_path_for_config,
};
pub use schema::{CONFIG_SCHEMA_VERSION, Config, OutputMode, SwitchKey, UnicodeForm};
pub use vntype_syllable::ToneStyle;
