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

# 跑 GPUI 壳（真窗；默认 auto 数据源）
run:
    cargo run -p cvau-shell

# 无窗冒烟
run-headless:
    cargo run -p cvau-shell -- --headless

# 强制 stub
run-stub:
    cargo run -p cvau-shell -- --stub

# clippy only
clippy:
    cargo clippy --workspace --all-targets -- -D warnings

# 单元测试
test:
    cargo test --workspace --all-targets

# release 打包 → dist/cvau.exe
release:
    powershell -NoProfile -File scripts/build-release.ps1

# Release 池：build + gh draft/upload + 覆盖 dist/cvau.exe + 启动（见 agentdocs/windows-release.md）
publish-release:
    powershell -NoProfile -File scripts/publish-release.ps1

# 对已有 Release：下载 → 覆盖稳定路径 dist/cvau.exe → 启动
launch-released:
    powershell -NoProfile -File scripts/launch-released.ps1

# 启动稳定验收路径（不下载）
launch-stable:
    powershell -NoProfile -File scripts/launch-stable.ps1
