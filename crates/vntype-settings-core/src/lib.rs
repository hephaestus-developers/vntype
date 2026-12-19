//! Lõi quản lý cấu hình, kiểm tra hợp lệ và khả năng giao diện theo hệ điều hành (`vntype-settings-core`).

pub mod capabilities;
pub mod view_model;

pub use capabilities::PlatformCapabilities;
pub use view_model::{SettingsViewModel, validate_and_save_json};
pub use vntype_config::macros_path_for_config;
