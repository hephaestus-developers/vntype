[CmdletBinding()]
param(
    [Parameter(Position = 0)]
    [string]$Command = "",
    [Parameter(ValueFromRemainingArguments = $true)]
    [string[]]$Rest = @()
)

$ErrorActionPreference = "Stop"

$RootDir = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
Push-Location $RootDir

function Show-Usage {
    Write-Host @"
VNType dev scripts (thay thế Justfile cho Windows)

Cách dùng:
  .\scripts\dev.ps1 <lệnh> [tham số...]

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
  settings    Chạy ứng dụng cấu hình vntype-settings
  ci          Chạy đầy đủ quy trình kiểm tra như trên CI (lint + check + test + doc)
  clean       Dọn dẹp thư mục target
"@
}

function Invoke-Cargo {
    param([string[]]$CargoArgs)
    & cargo @CargoArgs
    if ($LASTEXITCODE -ne 0) {
        throw "cargo $($CargoArgs -join ' ') thất bại với mã lỗi $LASTEXITCODE"
    }
}

function Invoke-Fmt       { Invoke-Cargo @("fmt", "--all") }
function Invoke-FmtCheck  { Invoke-Cargo @("fmt", "--all", "--", "--check") }
function Invoke-Clippy    { Invoke-Cargo @("clippy", "--workspace", "--all-targets", "--", "-D", "warnings") }
function Invoke-Lint      { Invoke-FmtCheck; Invoke-Clippy }

function Invoke-Check {
    Invoke-Cargo @("check", "--workspace", "--all-targets")
    Invoke-Cargo @("check", "-p", "vntype-syllable", "--no-default-features")
    Invoke-Cargo @("check", "-p", "vntype-core", "--no-default-features")
    Invoke-Cargo @("check", "-p", "vntype-core", "--no-default-features", "--features", "std")
}

function Invoke-Test {
    param([string[]]$ExtraArgs)
    Invoke-Cargo (@("test", "--workspace") + $ExtraArgs)
}

function Invoke-Bench {
    param([string[]]$ExtraArgs)
    Invoke-Cargo (@("bench", "-p", "vntype-syllable", "-p", "vntype-core", "-p", "vntype-engine", "-p", "vntype-adapter") + $ExtraArgs)
}

function Invoke-Doc {
    $prev = $env:RUSTDOCFLAGS
    $env:RUSTDOCFLAGS = "-D warnings"
    try {
        Invoke-Cargo @("doc", "--workspace", "--no-deps")
    } finally {
        if ($null -eq $prev) {
            Remove-Item Env:RUSTDOCFLAGS -ErrorAction SilentlyContinue
        } else {
            $env:RUSTDOCFLAGS = $prev
        }
    }
}

try {
    if ([string]::IsNullOrWhiteSpace($Command) -or $Command -in @("-h", "--help", "help")) {
        Show-Usage
        exit 0
    }

    switch ($Command) {
        "fmt"       { Invoke-Fmt }
        "fmt-check" { Invoke-FmtCheck }
        "clippy"    { Invoke-Clippy }
        "lint"      { Invoke-Lint }
        "check"     { Invoke-Check }
        "test"      { Invoke-Test $Rest }
        "bench"     { Invoke-Bench $Rest }
        "doc"       { Invoke-Doc }
        "build"     { Invoke-Cargo (@("build", "--workspace") + $Rest) }
        "release"   { Invoke-Cargo (@("build", "--workspace", "--release") + $Rest) }
        "cli"       { Invoke-Cargo (@("run", "-p", "vntype-cli", "--") + $Rest) }
        "settings"  { Invoke-Cargo (@("run", "-p", "vntype-settings", "--") + $Rest) }
        "ci" {
            Invoke-Lint
            Invoke-Check
            Invoke-Test @()
            Invoke-Doc
        }
        "clean"     { Invoke-Cargo @("clean") }
        default {
            Write-Error "Lệnh không hợp lệ: $Command"
            Show-Usage
            exit 1
        }
    }
} finally {
    Pop-Location
}
