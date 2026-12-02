# Development status

_Updated: 2026-12-02 · version 0.5.0 (in progress)_

## Completed (backend + UI + keyboard + tests)
* Workspace, engine/store/migration crates, Tauri shell, design system.
* Company create/alter/select, per-company SQLite file, schema migrations (auto-upgrade verified on an existing file), seeded chart of accounts.
* Groups and ledgers (create/alter/delete-if-unused, opening balances, GSTIN/state, tax type, bill-wise flag, credit period), chart of accounts.
* Vouchers: Contra, Payment, Receipt, Journal, Sales, Purchase, Credit Note, Debit Note, Memorandum;
  auto numbering, alteration with audit, cancellation, GST invoice mode, inline master creation.
* **Bill-wise accounting**: New/Agst/Advance/On Account allocations, Bill-wise Details screen with FIFO
  suggestion, invoices auto-raise bills with due dates, opening-balance bill, Receivables/Payables
  (bill-wise and party-wise with ageing buckets), always reconciling to ledger balances.
* **Users & security**: per-company Owner/Accountant/DataEntry/Viewer roles, Argon2 passwords, login,
  logout/switch user, change password, login history, permission checks inside the store,
  username on every audit entry.
* **Inventory**: units, stock groups, godowns, stock items (HSN, GST rate, avg/FIFO, reorder level,
  opening stock); item invoices (Ctrl+H), Stock Journal (Alt+F7) for transfers/consumption/production;
  negative-stock block; Stock Summary with item drill-down, Godown Summary, Reorder Status;
  closing stock in P&L and Balance Sheet; GSTR-1 HSN summary.
* Reports: Day Book, Trial Balance with drill-down, Profit & Loss, Balance Sheet, Ledger, Outstandings; CSV export; print.
* **GST**: dated HSN/SAC rate master (prefix match, cess), Taxable/Exempt/Nil/Non-GST natures,
  reverse charge, exports and SEZ (with IGST or LUT), GSTR-1 in sections (B2B, B2CL with dated
  threshold, B2CS, exports, credit notes, nil/exempt, HSN with UQC) plus JSON export (Alt+J),
  GSTR-3B tables 3.1/4/5/6.1 with statutory ITC set-off. Not certified; JSON must be validated in
  the GST Offline Tool.
* Backup (verified) and safe restore (Owner only); audit log viewer.
* Tally: read-only detection, XML import of accounting, bill allocations **and inventory** (units,
  stock groups, godowns, stock items with HSN/GST rate, item lines per godown, stock journals) with
  dry run, transactional import, ledger and stock reconciliation, multi-file merge.
* Modern x64 NSIS installer (v0.1 build; not rebuilt for v0.2 yet).

## Pending
Banking, printing, cost centres and multi-currency (v0.7): see below. Next: year-end close, payroll, manufacturing.

## Known issues
* Negative stock is checked on the voucher date only; a backdated outward entry can make later dates negative.
* Trial Balance does not show an opening-stock line (P&L and Balance Sheet do).
* Opening balances of bill-wise ledgers are a single "Opening Balance" bill.
* Company file is not encrypted; login protects the app, not the file (see SECURITY.md).
* Imported item vouchers carry no GST breakup (not in GST returns) and can only be cancelled, not altered.
* Tally opening stock in godowns other than Main Location is imported into Main Location.
* GSTR-1 JSON follows the community-documented offline-tool layout (no official GSTN schema); not yet validated in the Offline Tool.
* All purchase tax is treated as eligible ITC (no 17(5) blocking or reversals yet).
* Shortcut bindings not user-editable yet.

## Test results
`cargo test --workspace`: 53 passed. `vitest`: 5 passed. `cargo clippy -D warnings`: clean. `tsc`: clean.

## Build status
Debug app builds and runs. Modern x64 release installer built for v0.1; rebuild with `npm run tauri build`.
Legacy x86/x64, ARM64: not built.

## Compatibility
Windows 11 x64: smoke-tested. All other OS targets untested. No real Tally release tested.

## Next task
Extensions, LAN mode, remaining GST gaps. Year-end close is done (derived carry-forward; no closing-stock or opening-balance vouchers are posted). Gaps: cost centres and foreign currency are accounting-voucher only (not invoices); no opening balance on foreign-currency ledgers; no automatic realised exchange gain/loss; no budgets; printing gaps (payslips, voucher/receipt printing, cheque printing, email, direct PDF). In parallel
(needs outside help): validate GSTR-1 JSON in the GST Offline Tool and test real Tally exports.
