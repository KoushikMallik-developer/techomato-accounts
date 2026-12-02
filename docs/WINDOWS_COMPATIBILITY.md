# Windows compatibility

| Target | Status |
|---|---|
| Modern x64 (Windows 10/11) | **Built** (NSIS installer) and smoke-tested on Windows 11 x64 |
| Modern ARM64 | Not built (needs `aarch64-pc-windows-msvc` target + ARM64 test machine) |
| Legacy x64 (Windows 7 SP1/8/8.1) | Not built, **not supported** |
| Legacy x86 | Not built, **not supported** |

## Findings that shape the legacy build

* Tauri 2.12 dropped Windows 7 support (newer `windows`/`webview2-com` crates; the current
  WebView2 installer fails on Windows 7). 2.11.x is the last line usable there.
* Rust's tier-1 `*-pc-windows-msvc` targets require Windows 10 since Rust 1.78. Windows 7
  needs the tier-3 `x86_64-win7-windows-msvc` / `i686-win7-windows-msvc` targets (nightly,
  `-Zbuild-std`). The current code uses `Vec::pop_if` (Rust 1.86+), fine for nightly.
* Windows 7 can only run WebView2 up to version 109 (no further security updates).

Plan: a separate `apps/desktop-legacy` shell pinned to `tauri = "=2.11.*"` built with the win7
targets and a fixed WebView2 109 runtime, reusing all crates unchanged. If WebView2 109 proves
unreliable, fall back to a native Rust UI for the legacy shell. Online features (GST APIs) may
not work on Windows 7 due to TLS/certificate limits; core accounting does not need them.

Nothing here is claimed for Windows 7/8 until tested on real VMs.
