# Migration from Tally

Gateway → **Import from Tally** (or **Migrate from Tally** on the first screen).

1. **Source**: detect installations; browse the Tally application folder; browse the company
   data folder; select exported XML files; or select a folder of exports.
2. **Discovery** (read-only): finds `tally.exe`/`tallyprime.exe`, `tally.ini` `Data=` path,
   numbered company folders and any `.xml` exports beside the installation.
3. **Export from Tally**: Tally's company files are proprietary and are *not* read. Export
   masters (List of Accounts → Export → XML) and transactions (Day Book for the full period →
   Export → XML) from Tally itself.
4. **Dry run**: counts of new/existing groups, ledgers, vouchers, duplicates, cancelled,
   financial years, GST parties, unsupported objects, every validation error and warning.
   Nothing is written.
5. **Import**: a backup of the target company is taken first, then everything is written in
   **one transaction** (all-or-nothing). Records with errors are skipped and listed.
6. **Reconciliation**: when the export contains ledger closing balances, each is compared with
   the imported books. Status is `reconciled`, `discrepancies` or `unverified` — the import is
   never reported as successful merely because rows were inserted.

Safety: source files are opened read-only; nothing in the Tally folders is written. Re-running
an import skips vouchers already imported (`source_ref`) and reuses existing masters by name.

Mapping: Tally amount sign is inverted (Tally negative = Debit). Item-invoice vouchers are
handled by reading ledger amounts nested in `ACCOUNTINGALLOCATIONS.LIST`. Unknown voucher types
are created with a base type guessed from the name (default Journal). UTF-16 exports supported.

Bill allocations (`BILLALLOCATIONS.LIST` with `BILLTYPE`: New Ref / Agst Ref / Advance / On Account) are
imported and party ledgers become bill-wise, so outstanding reports work after migration. Lines
whose bill allocations don't add up are imported without them and listed as warnings.

## Inventory

* Masters: **units** (symbol, formal name, decimals, GST UQC), **stock groups** and **godowns**
  (hierarchy kept; unknown parents become top-level with a warning), **stock items** (group, base
  unit, HSN, IGST rate from GST details, costing method, opening quantity and value).
  "Main Location" maps to Techomato's Main Location. Opening stock held in other godowns is
  imported into Main Location (warned). Costing: "Avg. Cost" → average cost, FIFO → FIFO; other
  methods (LIFO, standard cost…) fall back to average cost with a warning.
* Item lines: `ALLINVENTORYENTRIES`/`INVENTORYENTRIES` and stock-journal
  `INVENTORYENTRIESIN`/`INVENTORYENTRIESOUT` lists. Direction from the list (IN/OUT) or
  `ISDEEMEDPOSITIVE`; godown per batch allocation (one line per godown); sales/purchase ledger from
  the nested accounting allocation; rate from `RATE` (rounded to paise), value from `AMOUNT`.
* Voucher types Stock Journal, Manufacturing Journal, Delivery Note, Receipt Note, Material In/Out
  and Rejections import as inventory-only stock journals. **Physical Stock vouchers are refused**
  (listed as errors) — enter the difference as a stock journal.
* Compound units/quantities ("1 Box 2 Nos") are simplified to the first figure and warned.
* **Reconciliation**: each item's closing quantity (and value, when exported) is compared with
  Techomato's as at the last voucher date. Quantity differences are discrepancies; value-only
  differences are listed separately (costing method / rounding).
* Imported item vouchers have no GST breakup, so they do not appear in GST returns. They cannot
  be altered without their items (which would silently drop stock); cancel and re-enter instead.

Not imported yet: batches/expiry/serials, opening stock per godown, compound unit conversions,
price lists, BOMs, opening bill breakup on ledger
masters, cost centres, payroll, GST rate details on masters. These are listed as "unsupported" in the preview.
