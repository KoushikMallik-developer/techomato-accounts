# Installers

| Target | How | Status |
|---|---|---|
| modern-x64 | `cd apps/desktop && npm run tauri build` → `target/release/bundle/nsis/` | working |
| modern-arm64 | `rustup target add aarch64-pc-windows-msvc` then `npm run tauri build -- --target aarch64-pc-windows-msvc` | not yet built/tested |
| legacy-x64 / legacy-x86 | separate shell pinned to Tauri 2.11 + win7 Rust targets | not started — see docs/WINDOWS_COMPATIBILITY.md |
