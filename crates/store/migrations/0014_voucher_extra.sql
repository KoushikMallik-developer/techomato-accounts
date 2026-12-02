-- Optional vouchers stay out of the books (in_books=0); post-dated ones are flagged for the post-dated summary.
ALTER TABLE vouchers ADD COLUMN optional INTEGER NOT NULL DEFAULT 0;
ALTER TABLE vouchers ADD COLUMN post_dated INTEGER NOT NULL DEFAULT 0;
-- Bank allocation of a payment, receipt or contra: how the money moved.
CREATE TABLE voucher_bank (
    voucher_id INTEGER PRIMARY KEY REFERENCES vouchers(id),
    txn_type   TEXT NOT NULL,
    inst_no    TEXT NOT NULL DEFAULT '',
    inst_date  TEXT,
    bank_name  TEXT NOT NULL DEFAULT ''
);
