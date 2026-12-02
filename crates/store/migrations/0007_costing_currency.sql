-- Cost centres: allocate the amount of a profit-and-loss ledger line across centres.
CREATE TABLE cost_centres (
    id        INTEGER PRIMARY KEY,
    name      TEXT NOT NULL UNIQUE COLLATE NOCASE CHECK (length(trim(name)) > 0),
    parent_id INTEGER REFERENCES cost_centres(id)
);
-- amount has the sign of the journal line it splits; per line the parts sum to the line amount.
CREATE TABLE cost_allocations (
    id             INTEGER PRIMARY KEY,
    voucher_id     INTEGER NOT NULL REFERENCES vouchers(id),
    line_no        INTEGER NOT NULL,
    cost_centre_id INTEGER NOT NULL REFERENCES cost_centres(id),
    amount         INTEGER NOT NULL CHECK (amount <> 0)
);
CREATE INDEX cost_allocations_voucher ON cost_allocations(voucher_id);
CREATE INDEX cost_allocations_centre ON cost_allocations(cost_centre_id);

-- Currencies. Rates are base units per 1 major foreign unit, x10000.
CREATE TABLE currencies (
    id       INTEGER PRIMARY KEY,
    symbol   TEXT NOT NULL UNIQUE COLLATE NOCASE CHECK (length(trim(symbol)) BETWEEN 1 AND 8),
    name     TEXT NOT NULL DEFAULT '',
    decimals INTEGER NOT NULL DEFAULT 2 CHECK (decimals BETWEEN 0 AND 3)
);
CREATE TABLE exchange_rates (
    currency_id INTEGER NOT NULL REFERENCES currencies(id),
    date        TEXT NOT NULL CHECK (date GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'),
    rate_e4     INTEGER NOT NULL CHECK (rate_e4 > 0),
    PRIMARY KEY (currency_id, date)
);
ALTER TABLE ledgers ADD COLUMN currency_id INTEGER REFERENCES currencies(id);
-- Foreign amount (minor units, signed like amount) and the rate used on a journal line.
ALTER TABLE journal_lines ADD COLUMN forex_amount INTEGER;
ALTER TABLE journal_lines ADD COLUMN rate_e4 INTEGER;
