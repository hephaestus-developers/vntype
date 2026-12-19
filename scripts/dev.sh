#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

usage() {
    cat <<'EOF'
VNType dev scripts (thay thế Justfile cho Linux/macOS)

Cách dùng:
  ./scripts/dev.sh <lệnh> [tham số...]

Các lệnh:
  fmt         Định dạng toàn bộ mã nguồn bằng rustfmt
  fmt-check   Kiểm tra định dạng mã nguồn (không ghi đè)
  clippy      Chạy clippy với toàn bộ cảnh báo ở mức lỗi
  lint        Chạy fmt-check + clippy
  check       Kiểm tra biên dịch workspace và các cấu hình no_std / features
  test        Chạy toàn bộ unit test trong workspace
  bench       Chạy bộ benchmark hiệu năng (Criterion)
  doc         Tạo tài liệu rustdoc và báo lỗi nếu có cảnh báo
  build       Biên dịch bản debug toàn workspace
  release     Biên dịch bản release tối ưu toàn workspace
  cli         Chạy công cụ dòng lệnh vntype-cli
  settings    Chạy ứng dụng cấu hình (vntype-linux-settings trên Linux)
  ci          Chạy đầy đủ quy trình kiểm tra như trên CI (lint + check + test + doc)
  clean       Dọn dẹp thư mục target
EOF
}

cmd="${1:-}"
if [[ -z "$cmd" || "$cmd" == "-h" || "$cmd" == "--help" || "$cmd" == "help" ]]; then
    usage
    exit 0
fi
shift

run_fmt() {
    cargo fmt --all
}

run_fmt_check() {
    cargo fmt --all -- --check
}

run_clippy() {
    cargo clippy --workspace --all-targets -- -D warnings
}

run_lint() {
    run_fmt_check
    run_clippy
}

run_check() {
    cargo check --workspace --all-targets
    cargo check -p vntype-syllable --no-default-features
    cargo check -p vntype-core --no-default-features
    cargo check -p vntype-core --no-default-features --features std
}

run_test() {
    cargo test --workspace "$@"
}

run_bench() {
    cargo bench -p vntype-syllable -p vntype-core -p vntype-engine -p vntype-adapter "$@"
}

run_doc() {
    RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps
}

run_build() {
    cargo build --workspace "$@"
}

run_release() {
    cargo build --workspace --release "$@"
}

run_cli() {
    cargo run -p vntype-cli -- "$@"
}

run_settings() {
    if [[ "$(uname -s)" == "Linux" ]]; then
        cargo run -p vntype-linux-settings -- "$@"
    else
        cargo run -p vntype-settings -- "$@"
    fi
}

case "$cmd" in
    fmt)       run_fmt ;;
    fmt-check) run_fmt_check ;;
    clippy)    run_clippy ;;
    lint)      run_lint ;;
    check)     run_check ;;
    test)      run_test "$@" ;;
    bench)     run_bench "$@" ;;
    doc)       run_doc ;;
    build)     run_build "$@" ;;
    release)   run_release "$@" ;;
    cli)       run_cli "$@" ;;
    settings)  run_settings "$@" ;;
    ci)
        run_lint
        run_check
        run_test
        run_doc
        ;;
    clean)     cargo clean ;;
    *)
        echo "Lệnh không hợp lệ: $cmd" >&2
        usage >&2
        exit 1
        ;;
esac
