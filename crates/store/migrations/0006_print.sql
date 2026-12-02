-- Print settings used on invoices. Logo is a data: URI (PNG/JPEG, size-checked in code).
ALTER TABLE company ADD COLUMN logo TEXT NOT NULL DEFAULT '';
ALTER TABLE company ADD COLUMN invoice_terms TEXT NOT NULL DEFAULT '';
ALTER TABLE company ADD COLUMN bank_details TEXT NOT NULL DEFAULT '';
ALTER TABLE company ADD COLUMN invoice_footer TEXT NOT NULL DEFAULT '';
ALTER TABLE company ADD COLUMN invoice_template TEXT NOT NULL DEFAULT 'A4' CHECK (invoice_template IN ('A4','A5','Thermal'));
