# Roadmap

Ordered by value. Each item is "done" only with backend, UI, keyboard flow, tests and docs.

1. ~~Bill-wise allocations, outstanding, ageing~~ (done v0.2). Remaining: opening bill breakup,
   interest on overdue bills, credit limits, registers per voucher type.
2. ~~Users, Argon2 login, roles~~ (done v0.2). Remaining: voucher-type/ledger-level permissions,
   approval workflow, session timeout, company file encryption.
3. ~~Inventory core~~ (done v0.3: units, stock groups/items, godowns, item invoices, stock journal,
   avg/FIFO valuation, stock in P&L/BS, stock summary/godown/reorder, HSN summary). Remaining:
   batches/expiry/serials, compound units, price lists, orders, delivery/receipt notes, physical
   stock, backdated negative-stock check, Tally inventory import, manufacturing (BOM).
4. ~~GST hardening~~ (done v0.4: dated HSN/SAC rate master, exempt/nil/non-GST, reverse charge,
   exports/SEZ, sectioned GSTR-1 + JSON, full GSTR-3B with statutory ITC set-off). Remaining:
   validate JSON in the GST Offline Tool with a professional, ITC eligibility/blocked credits,
   GSTR-2B reconciliation, CDNUR, imports, e-invoice/e-way bill.
5. ~~Tally bill allocations and inventory import~~ (done v0.5). Remaining: real Tally exports per
   release in the test lab, opening stock per godown, batches, physical stock, GST breakup on
   imported invoices, JSON exports, XML-port integration with a running Tally.
6. Banking: DONE (CSV reconciliation, cheque register, period lock); Excel import, cheque printing, deposit slips remain.
7. Cost centres, budgets, multi-currency, FY close and carry-forward, period lock.
8. Printing: invoice templates (A4/A5/thermal), PDF, email.
9. Scheduled/encrypted backups; backup before schema upgrade; custom data location.
10. Payroll; manufacturing (BOM, production); fixed assets/depreciation.
11. Legacy Windows 7/8 shell (Tauri 2.11 + win7 Rust targets) and ARM64 build, tested on VMs.
12. PostgreSQL store for LAN multi-user; extension system with sandboxing.


## v0.14 delivered
- Cheque printing (Cheque Register Alt+P, generic 203x90 mm leaf), payslip printing (Payslips Alt+P, one per page), direct PDF export (Alt+S on invoice, voucher and payslip print screens; Windows/WebView2).
- Rule 42 ITC reversal, monthly and provisional: ledger "Inputs used for" = Taxable/Exempt/Common; GSTR-3B 4(B)(2). Not yet: annual true-up and interest, Rule 43 capital goods.

## v0.13 delivered
- Voucher printing: Alt+P on a saved receipt, payment, journal or contra prints a voucher (Dr/Cr lines, amount in words, narration, signatory). Not yet: cheque printing, payslip printing, email/direct PDF.

## v0.12 delivered
- GST Section 17(5) blocked credit: mark a purchase/expense ledger "ITC blocked"; its tax is excluded from net ITC and shown at GSTR-3B 4(D)(1). Not yet: Rule 42/43 reversals, GSTR-2B reconciliation, GSTR-9.

## v0.11 delivered
- Manufacturing (Inventory Books, M): one bill of material per finished item; production posts a Stock Journal consuming components at average cost and valuing the finished goods at total cost. Not yet: multi-level BOMs, scrap/by-products, labour/overhead costing, production orders.

## v0.10 delivered
- Payroll (Gateway Z): employees (monthly gross, deduction %), monthly run with unpaid-day proration that posts one salary journal, payslip data per run, once per month (cancel the journal to redo). Not yet: separate pay heads/allowances, statutory PF/ESI/TDS rules, attendance, payment vouchers, printed payslips.

## v0.9 delivered
- Budgets (Gateway M): annual target per income/expense ledger vs actual, balance and % used. Not yet: monthly phasing, budgets on groups/cost centres.

## v0.8 delivered
- Year-end close (Gateway F): per-year list, checklist warnings, automatic backup, lock through year end; reopen the latest closed year. Income/expense ledgers restart each financial year and earlier profit is carried as "Profit & Loss A/c (brought forward)". Nothing is posted, so reopening needs no reversal.

## v0.7 delivered
- Cost centres: hierarchical masters, ledger-line allocation (single or split) on income/expense ledgers, summary with roll-up, ledger-wise breakup.
- Multi-currency: currency and dated exchange-rate masters, foreign-currency ledgers, foreign amount + rate per voucher line (exact conversion check), foreign currency position / revaluation report.
- Not yet: cost centres/currency on invoices, realised exchange differences posted automatically, budgets, cost categories, opening balances in foreign currency.
