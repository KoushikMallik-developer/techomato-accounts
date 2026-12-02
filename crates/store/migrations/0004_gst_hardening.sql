-- GST hardening: dated HSN/SAC rate master, supply natures, reverse charge, zero-rated supplies.
CREATE TABLE gst_rates (
    id             INTEGER PRIMARY KEY,
    -- HSN/SAC code or prefix (2-8 digits); the longest matching prefix wins.
    hsn            TEXT NOT NULL CHECK (length(hsn) BETWEEN 2 AND 8 AND hsn NOT GLOB '*[^0-9]*'),
    description    TEXT NOT NULL DEFAULT '',
    rate_bp        INTEGER NOT NULL CHECK (rate_bp BETWEEN 0 AND 10000),
    cess_bp        INTEGER NOT NULL DEFAULT 0 CHECK (cess_bp BETWEEN 0 AND 10000),
    effective_from TEXT NOT NULL,
    UNIQUE (hsn, effective_from)
);

ALTER TABLE stock_items ADD COLUMN tax_nature TEXT NOT NULL DEFAULT 'Taxable'
    CHECK (tax_nature IN ('Taxable','Exempt','NilRated','NonGst'));
ALTER TABLE ledgers ADD COLUMN tax_nature TEXT NOT NULL DEFAULT 'Taxable'
    CHECK (tax_nature IN ('Taxable','Exempt','NilRated','NonGst'));

-- GSTN unit quantity code (UQC) for the HSN summary.
ALTER TABLE units ADD COLUMN uqc TEXT NOT NULL DEFAULT '';
UPDATE units SET uqc = 'NOS' WHERE symbol = 'Nos';
UPDATE units SET uqc = 'KGS' WHERE symbol = 'Kg';
UPDATE units SET uqc = 'PCS' WHERE symbol = 'Pcs';

ALTER TABLE vouchers ADD COLUMN reverse_charge INTEGER NOT NULL DEFAULT 0 CHECK (reverse_charge IN (0,1));
ALTER TABLE vouchers ADD COLUMN supply_kind TEXT NOT NULL DEFAULT 'Regular'
    CHECK (supply_kind IN ('Regular','ExportWithTax','ExportLut','SezWithTax','SezLut'));
ALTER TABLE gst_lines ADD COLUMN tax_nature TEXT NOT NULL DEFAULT 'Taxable';
