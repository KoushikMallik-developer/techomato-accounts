-- Banking: reconciliation dates, cheque register; period lock.
-- Keyed by (voucher, ledger) not journal line, so altering a voucher keeps its reconciliation.
CREATE TABLE bank_recon (
    voucher_id INTEGER NOT NULL REFERENCES vouchers(id),
    ledger_id  INTEGER NOT NULL REFERENCES ledgers(id),
    bank_date  TEXT NOT NULL CHECK (bank_date GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'),
    PRIMARY KEY (voucher_id, ledger_id)
);

CREATE TABLE cheques (
    id         INTEGER PRIMARY KEY,
    ledger_id  INTEGER NOT NULL REFERENCES ledgers(id),
    kind       TEXT NOT NULL CHECK (kind IN ('Issued','Received')),
    number     TEXT NOT NULL CHECK (length(trim(number)) > 0),
    date       TEXT NOT NULL,
    amount     INTEGER NOT NULL CHECK (amount > 0),
    party      TEXT NOT NULL DEFAULT '',
    status     TEXT NOT NULL DEFAULT 'Pending' CHECK (status IN ('Pending','Cleared','Bounced','Cancelled')),
    voucher_id INTEGER REFERENCES vouchers(id),
    UNIQUE (ledger_id, kind, number)
);

-- Entries dated on or before this day cannot be created, altered or cancelled.
ALTER TABLE company ADD COLUMN lock_date TEXT;
