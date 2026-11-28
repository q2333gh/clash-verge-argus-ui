# clash-verge-argus-ui — agent / 本地常用入口
# 需要 just：https://github.com/casey/just

set windows-shell := ["powershell.exe", "-NoProfile", "-Command"]

default:
    @just --list

# 自动格式化
fmt:
    cargo fmt --all

# CI 对齐门禁
check:
    powershell -NoProfile -File scripts/check.ps1

# 跑 stub 壳
run:
    cargo run -p cvau-shell

# clippy only
clippy:
    cargo clippy --workspace --all-targets -- -D warnings

# 单元测试
test:
    cargo test --workspace --all-targets
