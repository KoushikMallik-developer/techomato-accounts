# Accounting engine

* **Money**: integer paise (`i64`). User input parsed exactly; more than 2 decimals rejected.
  No floating point anywhere in the money path (frontend also uses integer paise).
* **Journal**: `journal_lines` is the source of truth; every report is recomputed from it.
* **Posting**: a voucher is saved only if ≥2 lines, no zero lines, at least one Dr and one Cr,
  and Σ amounts = 0. Type rules: Contra uses only cash/bank; Payment must credit cash/bank;
  Receipt must debit cash/bank. Dates before *books beginning* are rejected.
* **Invoices** (Sales, Purchase, Credit Note, Debit Note): party line + item lines + tax lines
  built by `engine::voucher::invoice_lines`; GST ledgers found by tax type.
* **Alteration**: allowed for non-cancelled vouchers; lines are replaced in one transaction and
  the previous voucher (header + lines + GST) is written to the audit log.
* **Cancellation**: voucher and lines are kept, flagged cancelled, excluded from books, audited.
  Posted vouchers are never deleted. Ledgers with transactions cannot be deleted.
* **Memorandum** vouchers are stored but `in_books = 0`.
* **Statements**: Trial Balance / Group Summary (`summary`), Profit & Loss (trading section →
  gross profit, then indirect → net profit), Balance Sheet (accumulated P&L shown as
  "Profit & Loss A/c"; an opening-balance mismatch is shown as "Difference in opening
  balances", never hidden).

## Inventory

* Masters: units (0–3 decimals), stock groups, godowns (seeded "Main Location"), stock items
  (unit, group, HSN/SAC, GST rate, costing method, reorder level, opening quantity/value).
* Quantities are integer thousandths of a unit; line value = qty × rate rounded to paise.
* **Periodic stock method** (the Tally model): item invoices post their value to the chosen
  sales/purchase ledger; no cost-of-goods entries are made. Closing stock is valued per item
  from movements and appears in the P&L (Opening Stock Dr / Closing Stock Cr) and the Balance
  Sheet (Closing Stock). Opening stock at books beginning is part of opening balances, so it must
  be matched by a capital/ledger balance or it shows as "Difference in opening balances".
* Valuation: **Average cost** = (opening value + inward value) / (opening qty + inward qty);
  **FIFO** = remaining quantity at the most recent inward layers. Negative stock is valued at
  average rate.
* Item invoices: Sales/Debit Note move stock out, Purchase/Credit Note in. **Stock Journal**
  (Alt+F7) moves stock between godowns or records consumption/production; transfer legs of the
  same item net out so they don't distort valuation.
* **Negative stock is blocked**: an outward line may not take an item below zero in that godown
  on the voucher date. (Backdated entries can still leave later dates negative — not yet checked.)

## Bill-wise accounting

* Ledgers can maintain balances bill-by-bill (default on for Sundry Debtors/Creditors) with a
  default credit period. A line on such a ledger is split into allocations: **New Ref** (raises a
  bill), **Agst Ref** (settles one), **Advance**, **On Account**. Allocations must sum to the line.
* GST invoices raise a New Ref named after the voucher number, due after the credit period.
  Other vouchers open the Bill-wise Details screen on Enter after the amount; the engine suggests
  settling the oldest opposite bills first (`bills::suggest`), remainder On Account.
* Agst Ref must name an existing bill of that ledger; a New Ref name cannot be reused.
* A bill-wise ledger's opening balance is the bill "Opening Balance".
* Outstanding (`bills::outstanding`): pending per bill, age from bill date, overdue from due date.
  Whatever named bills don't explain becomes "On Account", so **each party's outstanding always
  equals its ledger balance** (tested). Cancelling a receipt reopens the bills it settled.

Known gaps: batches/expiry/serial numbers, compound units, price lists, delivery/receipt notes,
orders, standard cost, opening balances can't yet be split into several
bills, no interest on overdue bills, cost centres,
multi-currency, FY close/carry-forward, period locking. See ROADMAP.md.
