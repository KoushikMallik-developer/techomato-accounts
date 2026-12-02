# Testing

Run everything: `scripts/check.sh`.

| Suite | Covers |
|---|---|
| engine unit (18) | amount parsing/rounding, GST intra/inter/cess/half-rounding/inclusive, GSTIN checksum, balancing, type rules, invoice lines (multi-rate sale, inter-state purchase, credit note), TB/P&L/BS tie-out, opening difference |
| migration unit (4) | Tally XML masters+vouchers incl. item invoices and cancelled, UTF-16, non-Tally rejection, read-only detection |
| store integration (3+1) | full trading cycle on a real company file (opening, GST sale/purchase, receipt, payment, rejections, TB/P&L/BS, ledger, GSTR-1/3B, cancel, alter+audit, delete guard); backup/restore safety; Tally import dry-run/commit/reconcile/idempotency |
| engine bills (5) | allocation validation, ageing/overdue days, partial settlement + On Account reconciling to closing, FIFO suggestion, buckets |
| store billwise (2) | invoices raise bills with due dates, FIFO receipt, outstanding = ledger balance, bad Agst/duplicate New/mismatched totals refused, default On Account, cancel reopens bills, opening bill, alteration, payables |
| store security (1+2 unit) | role matrix, Argon2 round-trip, first-user-Owner, unique names, last-Owner guard, login required after reopen, DataEntry/Viewer limits, audit usernames, failed-login history |
| engine inventory (4) + statements stock (1) | qty parsing/formatting, line amounts, average cost, FIFO across layers, negative stock, stock in P&L/BS with balanced books |
| store inventory (2) | item purchase/sale with GST, insufficient-stock block, missing ledger, godown transfer, stock summary, avg vs FIFO closing, P&L gross profit with stock, BS balances, HSN summary, item register, delete guard, cancel returns stock, stock journal rules, master uniqueness/cycles |
| engine GST (4 new) | ITC utilisation order, B2CL date threshold, supply kinds/HSN validation, reverse charge and LUT posting no tax |
| store gst (2) | dated rate master with prefix match and cess on item invoices; exempt refusal; RCM purchase; export LUT/with tax; SEZ; B2B/B2CL/B2CS/exports/notes/nil sections; Jul vs Aug 2024 threshold; GSTR-3B tables; JSON shape |
| migration inventory (3 new) | units/stock groups/godowns/stock items with HSN + IGST rate + opening/closing, sale item line with godown batch and ledger link, stock journal IN/OUT, qty/rate parsing, multi-file merge keeps every section |
| store tally import (2) | inventory masters + item lines imported, stock reconciles to Tally closing, godown balances, alteration guard, idempotent rerun; quantity mismatch reported |
| frontend (vitest) | paise parsing/formatting, rates, accountant date formats |
| manual smoke (v0.5) | dev build: new company, Tally XML chosen in the file dialog, dry run with inventory counts, import reconciled, Stock Summary 20 → 15 Nos @ 100 = 1,500 (found and fixed a multi-file merge bug that dropped inventory masters) |
| manual smoke (v0.4) | dev build: HSN rate created, item invoice picks the dated rate (12%) over the item's own (18%), GSTR-1 sections and GSTR-3B; Quit closes the app |
| manual smoke (v0.3) | dev build: stock item creation, item sales invoice (GST from item), stock summary, P&L opening/closing stock — keyboard only |
| manual smoke (v0.2) | dev build on Windows 11: schema upgrade of an existing company, sale → receipt with Bill-wise Details (FIFO), receivables, enabling security, creating a DataEntry user, logging in as them — keyboard only |
| manual smoke | release build on Windows 11: company creation, GST invoice with Alt+C inline masters, receipt, TB/BS/Day Book — keyboard only |

Missing: UI automation tests, large-dataset/performance tests, real Tally exports, legacy OS runs.


## End-to-end tests (Playwright, real app)

`apps/desktop/e2e/` drives the real desktop app: the Tauri window (WebView2) is started with
`--remote-debugging-port` and Playwright attaches over CDP, so the real Rust backend and a
real company file are exercised with real keystrokes. Nothing is mocked. Each test starts the
app with a fresh throw-away data folder (`TECHOMATO_DATA_DIR`), so your own companies are never touched.

    cargo build -p techomato-accounts      # the debug exe is what gets launched
    cd apps/desktop
    npm run e2e                            # window is visible; SLOW=800 npm run e2e to slow it down
    npx playwright show-report             # screenshots of every step

Specs: `books` (company, ledgers, journal, trial balance, unbalanced entry refused), `banking`
(reconciliation, cheque register, period lock), `invoice` (GST invoice, print preview, templates,
PDF, bad GSTIN), `gst` (GSTR-1/3B vs invoices, JSON), `inventory` (stock item, item invoice, stock
summary, negative-stock guard), `security` (owner, roles, wrong password), `costing` (cost centres incl. roll-up and alteration; USD ledger, rates, revaluation report).

Not covered by e2e: native file dialogs (Tally import, statement CSV, logo choice) cannot be driven
through the web view; their logic is covered by the Rust tests. Physical printing is not tested.
