-- Annual budget per income/expense ledger, keyed by the financial year's first day.
-- amount is a positive magnitude in paise; the ledger's group decides whether it is a spend or earning target.
CREATE TABLE budgets (
    ledger_id INTEGER NOT NULL REFERENCES ledgers(id),
    fy_start  TEXT NOT NULL CHECK (fy_start GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'),
    amount    INTEGER NOT NULL CHECK (amount > 0),
    PRIMARY KEY (ledger_id, fy_start)
);
