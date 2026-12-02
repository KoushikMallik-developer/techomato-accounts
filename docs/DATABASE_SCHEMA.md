# Database schema

Source of truth: `crates/store/migrations/*.sql` (applied automatically on open).
One SQLite file per company. Money columns are INTEGER paise, signed (+Dr / −Cr).

| Table | Purpose |
|---|---|
| company | single row (id=1): name, address, state code, GSTIN, PAN, FY start, books from |
| account_groups | hierarchy (parent_id), nature (Assets/Liabilities/Income/Expenses), affects_gross_profit, reserved |
| ledgers | name (unique, case-insensitive), group, opening balance, GSTIN, state, tax_type (CGST/SGST/IGST/CESS), bill_wise, credit_days |
| voucher_types | name, base_type, prefix/suffix, next_number |
| vouchers | header: type, number, date, party, place of supply, is_invoice, in_books, cancelled, source_ref (migration id, unique) |
| journal_lines | the journal: voucher_id, line_no, ledger_id, amount (CHECK amount <> 0) |
| gst_lines | per-rate taxable value and CGST/SGST/IGST/cess per invoice line |
| bill_allocations | bill-wise split of a journal line: ref_type (New/Agst/Advance/OnAccount), bill name, amount, due date |
| units / stock_groups / godowns | inventory masters (godown 1 = Main Location) |
| stock_items | unit, group, HSN, GST rate, valuation (Avg/FIFO), reorder level, opening qty (thousandths) and value |
| inventory_lines | item lines of vouchers: item, godown, signed qty (+in/−out), rate, amount, sales/purchase ledger |
| gst_rates | HSN/SAC (prefix) rate and cess with effective-from date |
| users | username (unique, case-insensitive), Argon2 password hash, role (Owner/Accountant/DataEntry/Viewer), active |
| login_history | every login attempt with success flag |
| audit_log | every create/alter/cancel/delete/backup/import/login with the acting username; alteration stores the prior voucher as JSON |
| import_jobs | migration history with full JSON report |
| backup_history | backups taken and whether verification passed |

Rules enforced in the database: foreign keys, unique names, non-zero lines, date format,
nature values, single company row. Balance (Σ lines = 0) is enforced by the engine before
every write, inside the same transaction.

Migrations: `0001_initial`, `0002_billwise_users` (bill-wise columns/tables, users; bill-wise on
for existing party ledgers), `0003_inventory` (inventory tables, Stock Journal type, default units,
`gst_lines.item_id/qty` for the HSN summary), `0004_gst_hardening` (rate master; tax nature on
items, ledgers and GST lines; unit UQC; voucher reverse charge and supply type). Applied automatically when a company is opened.

Not yet present (planned with their modules): cost centres, stock tables, bank statements, payroll, budgets, attachments.


## Cost centres and currencies (migration 0007)
- `ledgers.itc_use` (Taxable/Exempt/Common): Rule 42 usage of inputs.
- `ledgers.itc_blocked`: Section 17(5) flag; purchases on such a ledger give no input credit.
- `boms(finished_item_id PK, output_qty)`, `bom_components(finished_item_id, item_id, qty)`: recipes; production is an ordinary Stock Journal.
- `employees`, `payroll_runs(month PK, voucher_id)`, `payroll_lines(month, employee_id, unpaid_days, gross, deduction)`: payroll; each run posts one Journal.
- `budgets(ledger_id, fy_start, amount)`: positive annual target for an income/expense ledger.
- `year_closes(fy_end PK, closed_at, closed_by, net_profit)`: one row per closed year; closing also sets `company.lock_date`.
- `cost_centres(id, name, parent_id)`; `cost_allocations(voucher_id, line_no, cost_centre_id, amount)` where `amount` has the sign of the journal line it splits and the parts per line sum exactly to the line amount. Only income/expense ledger lines may be allocated.
- `currencies(symbol, name, decimals)`, `exchange_rates(currency_id, date, rate_e4)` (rate = base units per 1 foreign unit x 10,000, latest on or before the voucher date).
- `ledgers.currency_id`; `journal_lines.forex_amount` (signed minor units) and `rate_e4`. The base-currency `amount` stays the source of truth for every report; the foreign amount must convert to it exactly (half away from zero) or the voucher is rejected.
