# Techomato Accounts

Offline-first, keyboard-driven desktop accounting for Indian businesses, with GST and a
Tally migration path. Independently implemented: no Tally code, assets or branding.

> **Status: early development (v0.1).** Core double-entry accounting, GST invoices, reports,
> backup/restore and Tally XML import work and are tested. Inventory, payroll, banking,
> manufacturing, users/permissions and legacy Windows builds are **not built yet**.
> See [docs/DEVELOPMENT_STATUS.md](docs/DEVELOPMENT_STATUS.md). Not certified for GST filing.

## Layout

```
crates/engine      pure accounting rules: money, vouchers, GST, statements (no I/O)
crates/store       per-company SQLite store: masters, posting, reports, backup, import
crates/migration   read-only Tally discovery + Tally XML parser -> canonical model
apps/desktop       Tauri 2 shell (src-tauri) + React/TypeScript UI (src)
docs/              architecture, engine, GST, migration, compatibility, status, roadmap
```

## Build and run (Windows 10/11 x64)

Prerequisites: Rust (stable), Node.js 20+, WebView2 (preinstalled on Windows 10/11).

```sh
cd apps/desktop
npm install
npm run tauri dev        # run the app
npm run tauri build      # release exe + NSIS installer in target/release/bundle/nsis
```

Checks: `scripts/check.sh` (fmt, clippy, Rust tests, TypeScript, frontend tests, build).

## Documentation

[Architecture](docs/ARCHITECTURE.md) · [Database schema](docs/DATABASE_SCHEMA.md) ·
[Accounting engine](docs/ACCOUNTING_ENGINE.md) · [GST engine](docs/GST_ENGINE.md) ·
[Migration guide](docs/MIGRATION_GUIDE.md) · [Tally compatibility](docs/TALLY_COMPATIBILITY.md) ·
[Windows compatibility](docs/WINDOWS_COMPATIBILITY.md) · [Keyboard shortcuts](docs/KEYBOARD_SHORTCUTS.md) ·
[Installation](docs/INSTALLATION.md) · [Backup & restore](docs/BACKUP_AND_RESTORE.md) ·
[Security](docs/SECURITY.md) · [Testing](docs/TESTING.md) · [Status](docs/DEVELOPMENT_STATUS.md) ·
[Roadmap](docs/ROADMAP.md)
