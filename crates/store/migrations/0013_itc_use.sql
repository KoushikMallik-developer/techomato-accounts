-- How a purchase/expense ledger's inputs are used, for the proportional ITC reversal (Rule 42):
-- Taxable = only for taxable supplies, Exempt = only for exempt supplies, Common = for both.
ALTER TABLE ledgers ADD COLUMN itc_use TEXT NOT NULL DEFAULT 'Taxable' CHECK (itc_use IN ('Taxable','Exempt','Common'));
