# Architecture

Modular monolith in a Cargo workspace. Business rules live once, in Rust, independent of
the desktop shell, so a legacy shell (Windows 7) or a server can reuse them unchanged.

```
React UI (apps/desktop/src)  ──invoke──▶  Tauri commands (src-tauri/src/lib.rs, no rules)
                                                 │
                         ┌───────────────────────┼─────────────────────┐
                 techomato-store          techomato-migration     techomato-engine
            (SQLite, posting, reports,   (Tally detect + XML →    (money, voucher balancing,
             backup, import engine)       canonical model)         GST, statements; pure)
```

* **engine** — no I/O. Money is `i64` paise; `rust_decimal` only for rate maths. Signed
  amounts: + Debit / − Credit. Validation (`validate_balanced`, type rules), GST invoice line
  construction, Trial Balance / P&L / Balance Sheet from ledger balances.
* **store** — one SQLite file per company (`*.tacc`) = physical isolation; no query can
  reach another company. sqlx with bound parameters only, embedded migrations, transactions
  for every multi-row write. Reports are computed from posted journal lines on every call.
* **migration** — adapters produce `SourceData`; the store's import engine does dry-run,
  transactional commit, idempotent re-run and reconciliation.
* **desktop** — Tauri 2. The UI keeps a navigation stack of screens (Tally-style Esc to go
  back), one centralised keyboard registry (`keyboard.ts`) with layered priorities
  (modal > open picker > screen > global) and one configurable `SHORTCUTS` table.

## Deviations from the suggested 25-crate layout

The suggested layout (separate crates for ledger, vouchers, gst, reports, …) is not used yet:
with only one implementation of each, separate crates add build and API surface without
benefit. Modules inside `engine`/`store` follow the same boundaries and can be split out when
a second consumer appears (e.g. PostgreSQL store for LAN mode).

## Multi-user / LAN (planned)

SQLite files must never be shared over a network drive for concurrent use. LAN mode will add a
PostgreSQL implementation of the store behind the same API; the engine is storage-agnostic.
