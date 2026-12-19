# Changelog

Tất cả thay đổi đáng chú ý của **VNType** được ghi lại tại tệp này.

Định dạng tuân theo [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), và phiên bản sử dụng quy tắc `{year}.{month}.{number}`.

## [Unreleased]

## [2026.12.2] - 2026-12-19

### Removed

- **`vntype-engine`**: Bỏ khôi phục từ khi xoá dấu cách (`restore_after_space`) và hoàn tác gõ tắt (`macro_undo`), cùng các tuỳ chọn tương ứng trên mọi nền tảng. `Backspace` giờ luôn xoá đúng một ký tự đang hiển thị. Khoá cũ trong `config.json` được bỏ qua. Để sửa dấu từ vừa gõ, dùng `edit_previous_word`.
- Bỏ hoàn toàn hồ sơ theo ứng dụng (`AppProfile`, `app_profiles`), gồm độ trễ, kiểu gõ và chế độ xuất chữ riêng cho từng ứng dụng; khoá cũ trong `config.json` được bỏ qua.
- **`vntype-fcitx5`, macOS**: Luôn dùng vùng gạch chân (Preedit), kể cả trong terminal.
- Bỏ danh sách loại trừ (`excluded_apps`) và bật/tắt theo từng ứng dụng (`per_app_mode`, `app_modes`). Trạng thái bật/tắt tiếng Việt giờ dùng chung (`default_vietnamese`).
- **`vntype-ffi`**: Bỏ `vnt_controller_app_profile_json` và `vnt_controller_profile_output_mode`; `vnt_controller_focus_changed` không còn tham số `app_id`.
- Bỏ gõ tắt cụm nhiều từ và gõ tắt khi đang tắt tiếng Việt (`macro_in_off_mode`); cả hai gần như không hoạt động trên mọi nền tảng.

### Added

- **`vntype-ffi`**: Thêm `vnt_config_load_with_macros_json`.

### Changed

- **`vntype-ibus`**: Đã chọn VNType thì luôn gõ tiếng Việt, không phụ thuộc `default_vietnamese`; việc chuyển Việt/Anh do IBus đảm nhận. Bỏ ô "Bật tiếng Việt mặc định" trong cửa sổ cài đặt Linux.
- **`vntype-engine`**: Chỉ giữ nguyên phím thô sau `.`, `/`, `-`, ... trong ô địa chỉ web. Ở ô văn bản thường, `và/hoặc` hay `Hà-Nội` gõ được bình thường.

### Fixed

- **`vntype-fcitx5`**: Không gõ tiếng Việt trong ô mật khẩu khi quay lại ô đó từ lần thứ hai.
- **`vntype-fcitx5`**: Phím chuyển Việt/Anh áp dụng cho mọi cửa sổ và được lưu lại.
- **`vntype-fcitx5`, Windows, macOS**: Nạp gõ tắt từ `macros.txt`; trước đây chỉ IBus đọc tệp này.
- **`vntype-engine`**: Từ đầu dòng mới sau dấu câu + `Enter`, hoặc sau phím di chuyển, có dấu bình thường.
- **`vntype-engine`**: Gõ tắt vẫn bung khi từ khoá bị khôi phục về phím thô (ví dụ `text`).
- **`vntype-config`**: Một giá trị sai trong `config.json` không còn làm mất các tuỳ chọn khác; tệp hỏng cú pháp được chép sang `config.json.bak` trước khi ghi đè.
- **Ứng dụng cài đặt**: Không ghi đè thay đổi được lưu từ nơi khác (menu IBus, khay hệ thống) trong lúc cửa sổ đang mở.
- **Windows**: Phím chuyển Việt/Anh áp dụng cho cả ứng dụng dùng TSF; TSF nhận ra ô mật khẩu qua `InputScope` và không nạp lại cấu hình giữa từ.
- **Windows**: Bấm chuột hoặc đổi cửa sổ giữa từ không còn làm phím kế tiếp xoá nhầm chữ.
- **`vntype-ffi`**: Bổ sung các hàm còn thiếu trong `symbols.exports`.
- Nâng `serde_json` lên 1.0.157 (RUSTSEC-2026-0649, RUSTSEC-2026-0650, RUSTSEC-2026-0659).
- **`vntype-ibus`**: Không làm hỏng chữ khi văn bản chứa ký tự ẩn `U+200B`; ký tự này được coi là ranh giới từ.
- **`vntype-ibus`**: Xử lý `ContentType` đúng thứ tự với phím, không bắt phím đầu tiên khi ô vừa chuyển thành ô mật khẩu.
- **`vntype-ibus`**: Tự khởi tạo lại engine khi gặp lỗi nội bộ và giữ chữ đang gõ, không cần chọn lại bộ gõ.
- **`vntype-ibus`**: Nhận diện terminal (`IBUS_INPUT_PURPOSE_TERMINAL`); giữ loại ô nhập (gồm mật khẩu) khi focus quay về; `ContentType` lặp lại không chốt từ đang gõ.
- **`vntype-engine`, `vntype-adapter`**: Trong terminal, `Escape` giữ chữ có dấu và tới được chương trình (Vim); không nạp lại từ cũ, bỏ qua surrounding không đáng tin, không tự viết hoa lệnh.
- **`vntype-engine`**: Giữ trạng thái escaped/literal qua `Backspace`, để `exit` (gõ `exxit`) không bị ghép lại thành `ẽ`.
- **`vntype-engine`, `vntype-adapter`, `vntype-ibus`**: Không khôi phục hoặc thay thế từ đã chốt khi ứng dụng không cung cấp surrounding text (ví dụ terminal).
- **`vntype-core`**: Ghi nhận cờ `undo_repeat` khi hoàn tác dấu bằng phím lặp liền kề (`ww`, `aaa`, ...) để không khôi phục ngược lại chuỗi phím thô khi gõ tiếp (ví dụ `dowwn` → `down`).

## [2026.12.1] - 2026-12-02

### Fixed

- **Linux (`vntype-ibus`)**:
  - Nhận `ContentType` qua thuộc tính D-Bus để tắt bộ gõ trong ô mật khẩu; nhận `Destroy` qua `org.freedesktop.IBus.Service` để engine được giải phóng.
  - Không sửa/xoá nhầm chữ khi con trỏ rời từ đang sửa hoặc khi đổi ô nhập.
  - Xử lý lệnh D-Bus theo đúng thứ tự; phát ngay tín hiệu sau `SetCapabilities`.
  - Chốt từ khi nhấn phím chức năng và `Shift+Tab`; không chèn sai ký tự với keysym cũ; thêm `KP_Equal`.
  - Menu không ghi đè cấu hình vừa đổi từ bên ngoài; không để lại tiến trình zombie; sửa `--xml`.
  - Log debug không ghi phím mật khẩu và được tạo với quyền chỉ chủ sở hữu đọc.

## [2026.11.5] - 2026-11-28

### Fixed

- **Linux (`vntype-ibus`, `packaging`)**:
  - Ánh xạ đầy đủ các phím Numpad (`KP_0..=KP_9`, toán tử, `KP_Space`, `KP_Tab`, điều hướng/xóa) trong `keymap.rs` và lọc thêm cờ `IBUS_HANDLED_MASK`.
  - Flush preedit đang mở khi nhấn `Alt+,` hoặc `Alt+Z`, đồng thời đặt lại cờ phụ trợ trong `set_content_type`, `disable`, và khi nhấn `Backspace` kèm modifier hệ thống.
  - Chuyển `UpdatePreeditText` sang chế độ `IBUS_ENGINE_PREEDIT_COMMIT`, xóa sạch bộ đệm preedit trên `ibus-daemon` khi `HidePreeditText`, và chỉ reset nội bộ trong `FocusOut` khi `preedit_visible == true` để tránh mất hoặc nhân đôi chữ.
  - Xử lý đầy đủ `Disable`, `Destroy` (dừng actor thread và gỡ object D-Bus), `SetCapabilities` (`IBUS_CAP_PREEDIT_TEXT` và `IBUS_CAP_SURROUNDING_TEXT`), và tự thoát tiến trình khi mất kết nối `ibus-daemon`.
  - Đồng bộ lại menu IBus trên Top Bar khi `config.json` thay đổi từ bên ngoài.
  - Bổ sung `<setup>` và `@VERSION@` vào `vntype.xml.in`, đồng thời đóng gói đầy đủ `vntype-linux-settings`, `.desktop` và biểu tượng trong `package-rpm.sh` và `install-source.sh`.

### Changed

- **Hiệu năng & Độ trễ (`vntype-engine`, `vntype-adapter`, `vntype-ibus`)**:
  - Áp dụng **Pass-Through Backspace** cho từ đã `adopted` ở chế độ `Preedit` (cập nhật ngầm trạng thái và đồng bộ `surrounding_before` trong `AdapterController` để giữ `Backspace` liên tục mượt như gõ gốc).
  - Thêm fast-path trả sớm ở cửa ngõ D-Bus `process_key_event`, tái sử dụng cặp kênh `ActorHandle`, và bổ sung `has_display()` / `has_display_text()` để loại bỏ cấp phát `String` thừa trên hot-path.

## [2026.11.4] - 2026-11-26

### Fixed

- **Linux (`vntype-ibus`)**: Bỏ qua các sự kiện `SetSurroundingText` trễ bị thiếu ký tự phân tách (dấu cách, dấu câu) ngay sau `CommitText` / `ReplaceText`, khắc phục lỗi `adopt_previous_word` nạp nhầm từ trước đó và làm hỏng chữ khi gõ liên tiếp.
- **Linux (`vntype-fcitx5`, `package-deb.sh`)**: Truyền `-DVNTYPE_STATIC_LIB` theo đúng profile (`debug`/`release`) khi đóng gói `.deb`, và tự động chọn `target/debug` trong `CMakeLists.txt` khi `CMAKE_BUILD_TYPE=Debug`.

## [2026.11.3] - 2026-11-25

### Fixed

- **Linux (`vntype-ibus`)**:
  - Bổ sung nhận diện `IBUS_MOD4_MASK` (`Super`/Windows), `IBUS_MOD5_MASK` (`AltGr`) và `IBUS_HYPER_MASK` trong `translate_ibus_key` để không ăn nhầm tổ hợp phím hệ thống như đang gõ chữ.
  - Không dùng `ForwardKeyEvent` + `handled = true` cho tổ hợp có modifier hệ thống (`Ctrl`, `Alt`, `Super`, `Hyper`, `Meta`) khi đang có preedit; vẫn `CommitText` + `HidePreeditText` rồi trả `handled = false` để sự kiện phím thật đi thẳng qua compositor/ứng dụng.
  - Bỏ chặn `Alt+Z` trong `vntype-ibus` (tương tự `Alt+,`) để nhường phím tắt cho ứng dụng và hệ thống.

### Added

- **Tài liệu & Quy trình GitHub**:
  - Bổ sung bộ tài liệu đầy đủ trong `docs/` (`OVERVIEW.md`, `ARCHITECTURE.md`, `CORE_ENGINE.md`, `ADAPTER_AND_FFI.md`, `TESTING_AND_DEBUGGING.md`, `RELEASE.md`, `TROUBLESHOOTING.md`, `adr/0001..0004`, và `platforms/{linux,windows,macos}.md`).
  - Bổ sung mẫu Issue/PR, `dependabot.yml`, `release.yml`, `SECURITY.md`, `CONTRIBUTING.md` và `CODE_OF_CONDUCT.md` trong `.github/`.

## [2026.11.2] - 2026-11-25

### Fixed

- **Linux (`vntype-ibus`)**: Bỏ qua sự kiện phím có cờ `IBUS_IGNORED_MASK` trong `translate_ibus_key` để tránh xử lý lặp các phím đã được chuyển tiếp, khắc phục hiện tượng nuốt dấu.
- **Lõi (`vntype-engine`)**: Đặt lại `FieldKind::Text` trong `ImeSession::focus_changed` khi chuyển tiêu điểm để tránh kẹt trạng thái ô nhập đặc biệt (URL, mật khẩu) từ cửa sổ trước.

### Changed

- **Linux (`vntype-ibus`)**:
  - Cắt cửa sổ `SetSurroundingText` tối đa 128 ký tự trước con trỏ khi xử lý và ghi log.
  - Bỏ phát tín hiệu `RegisterProperties` lặp lại trong `FocusIn` (chỉ đăng ký menu khi `Enable`) để giảm lag khi chuyển focus.
  - Theo dõi `preedit_visible` để không phát `HidePreeditText` thừa khi xóa từ đã adopt bằng `Backspace` hoặc trong các đợt `Reset`.
  - Áp dụng debounce 2 giây cho `reload_config_if_needed` khi `FocusIn` và tối ưu macro `debug_log!` (không cấp phát chuỗi ở bản release, giữ sẵn file handle ở bản debug).

## [2026.11.1] - 2026-11-24

### Added

- **Linux (`vntype-linux-settings`, `vntype-ibus`)**:
  - Bổ sung tệp `.desktop` (`dev.hephaestus.vntype.settings.desktop`) và biểu tượng `vntype.svg` vào `/usr/share/applications/` và `/usr/share/icons/hicolor/scalable/apps/` (tích hợp trong `package-deb.sh` và `install.sh`), kèm `icon_name` cho cửa sổ GTK3.

### Fixed

- Sửa cảnh báo `clippy::collapsible_if` trong `build.rs` của `vntype-settings` và `vntype-hook`, cùng định dạng re-export trong `vntype-engine`.

## [2026.11.0] - 2026-11-24

### Added

- **Lõi xử lý tiếng Việt (`vntype-syllable`, `vntype-core`, `vntype-engine`, `vntype-config`, `vntype-adapter`, `vntype-ffi`)**:
  - Hỗ trợ đầy đủ các kiểu gõ `Telex`, `Simple Telex`, `VNI`, `VIQR` và 18 bảng mã tiếng Việt (`Unicode NFC/NFD`, `TCVN3`, `VNI Windows`, `VIQR`, v.v.).
  - Hỗ trợ quy tắc đặt dấu mới/cũ, kiểm tra chính tả, cho phép gõ tự do (`free_typing`), tự động khôi phục phím với từ sai (`auto_restore_keys`), sửa từ trước bằng `Backspace`, tự viết hoa đầu câu, giữ chữ hoa 2 chữ cái đầu, và bảng gõ tắt (`macros.txt`).
  - Hỗ trợ bật/tắt theo từng ứng dụng (`per_app_mode`) và nhận diện ô nhập mật khẩu/URL.
  - Công cụ dòng lệnh `vntype-cli` và tầng C ABI (`vntype-ffi`).
- **Windows (`vntype-hook`, `vntype-settings`, `vntype-tsf`, `vntype-win-ipc`)**:
  - Trình nền `WH_KEYBOARD_LL` + TSF COM DLL, biểu tượng khay hệ thống `V`/`E` với menu phân nhóm (Bảng mã, Kiểu gõ).
  - Giao diện cài đặt Win32 thuần chuẩn Windows 11 (`ComCtl32 v6`), hỗ trợ `PerMonitorV2` DPI (`WM_DPICHANGED`), logo ứng dụng (`vntype.ico`), cơ chế single-instance, và chuyển đổi giao diện song ngữ Việt / Anh.
  - Phím tắt chuyển ngôn ngữ `Ctrl + Shift` và `Alt + Z`, tùy chọn gửi Unicode qua Clipboard, phát chuông và thông báo phản hồi khi chuyển trạng thái, khởi động cùng Windows, và mở hộp thoại khi khởi động.
  - Script đóng gói bản portable `.zip` (`packaging/windows/package-zip.ps1`).
- **Linux & macOS**:
  - Daemon `linux-ibus` (D-Bus), addon `linux-fcitx5`, giao diện cài đặt GTK3 thuần trên Linux và script đóng gói `.deb` / `.rpm`.
  - Module InputMethodKit và giao diện cài đặt SwiftUI thuần trên macOS cùng script đóng gói macOS.
- **Tài liệu & Benchmark**:
  - `README.md` kèm ảnh minh họa giao diện Windows & Linux, `DEVELOPMENT.md`, giấy phép `MIT` (`LICENSE`) và bộ benchmark Criterion.

### Changed

- Tách tầng `vntype-settings-core` dùng chung cho mọi nền tảng và đưa bảng mã tĩnh ra `data/charsets` sinh mã qua `build.rs`.
- Chuyển giao diện cài đặt Windows từ `eframe` sang Win32 API thuần siêu nhẹ.
- Áp dụng quy tắc phiên bản `{year}.{month}.{number}` bắt đầu từ `2026.11.0`.

[unreleased]: https://github.com/hephaestus-developers/vntype/compare/v2026.12.1...HEAD
[2026.12.1]: https://github.com/hephaestus-developers/vntype/compare/v2026.11.5...v2026.12.1
[2026.11.5]: https://github.com/hephaestus-developers/vntype/compare/v2026.11.4...v2026.11.5
[2026.11.4]: https://github.com/hephaestus-developers/vntype/compare/v2026.11.3...v2026.11.4
[2026.11.3]: https://github.com/hephaestus-developers/vntype/compare/v2026.11.2...v2026.11.3
[2026.11.2]: https://github.com/hephaestus-developers/vntype/compare/v2026.11.1...v2026.11.2
[2026.11.1]: https://github.com/hephaestus-developers/vntype/compare/v2026.11.0...v2026.11.1
[2026.11.0]: https://github.com/hephaestus-developers/vntype/releases/tag/v2026.11.0
