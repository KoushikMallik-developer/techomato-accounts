# GST engine

> Not certified. All GST output must be reviewed by a qualified GST professional before filing.

## Rates (data, not code)
* **HSN/SAC rate master** (Masters → GST Rate): rate and cess with an **effective-from date**.
  The longest matching HSN prefix wins (e.g. `8471` over `84`), then the latest effective date
  on or before the invoice date. A rate change is a new row; old rows keep past invoices right.
* Item invoices take the rate from the master; if the master has no entry, the item's own rate;
  the user can still override a line. Accounting invoices take the rate typed on the line.

## Supply character
* **Nature** on stock items and on sales/purchase ledgers: Taxable, Exempt, Nil rated, Non-GST.
  Non-taxable lines cannot carry a rate (refused, not silently zeroed).
* **Supply type** on sales and credit notes: Regular, Export with IGST, Export under LUT/bond,
  SEZ with IGST, SEZ under LUT/bond. Zero-rated supplies are always inter-state; under LUT no tax
  is charged. Exports default the place of supply to 96 (other country).
* **Reverse charge** on purchases (and outward RCM supplies): tax is computed for the registers but
  not charged on the invoice. Books: party and expense at taxable value only; the recipient's
  liability and its input credit offset in the same duty ledgers, and the cash payment of RCM tax
  is booked when paid.

## Calculation
* Intra-state: CGST + SGST/UTGST, each half the rate, each rounded to paise half-away-from-zero.
  Inter-state: IGST. Cess per line. GSTIN validated (format, state, PAN, mod-36 check digit).

## Returns
* **GSTR-1**: B2B (incl. reverse charge and SEZ), B2C Large (inter-state above the threshold),
  B2C Small (by place of supply and rate), Exports (WPAY/WOPAY), Credit notes (sales returns),
  Nil/Exempt/Non-GST (table 8 categories), HSN summary with UQC and quantity.
  * B2CL threshold is date-effective: Rs 2.5 lakh before 1 Aug 2024, Rs 1 lakh from then
    (Notification 12/2024-CT). GSTN's portal applied the change later — check the advisory for the
    period you file.
* **GSTR-1 JSON** (Alt+J, one calendar month): offline-tool layout — `gstin`, `fp`, `b2b`, `b2cl`,
  `b2cs`, `exp`, `cdnr`, `nil`, `hsn`. GSTN publishes **no official schema**; field names follow the
  commonly documented layout. **Validate in the GST Offline Tool before uploading.** Not exported
  (listed as warnings): credit notes to unregistered persons (CDNUR), lines without HSN.
  Dates are `dd-mm-yyyy`; amounts are converted to decimal numbers only at serialisation.
* **GSTR-3B**: 3.1(a)–(e), outward RCM (info), 4(A)(3), 4(A)(5), 4(C), table 5 (inter/intra), and
  6.1 payment: liability settled from ITC in the statutory order (Section 49 / Rule 88A — IGST
  credit first to IGST, then CGST/SGST; CGST and SGST never cross; cess only to cess), cash
  payable for forward charge and reverse charge, credit carried forward.

## Direction conventions
Sales and Credit Notes are outward (credit note = sales return, negative). Purchases and Debit
Notes are inward (debit note = purchase return, reduces ITC). Supplier-side debit notes for
additional consideration are not modelled yet.

## Not done
ITC eligibility/blocked credits (17(5)), reversals (4B), GSTR-2B reconciliation, GSTR-9, imports
of goods/services, deemed exports, e-commerce (table 14/3.1.1), amendments, CDNUR, TDS/TCS,
interest/late fee, e-invoice (IRN) and e-way bill integrations, portal upload.
