-- Bill-wise accounting and user security.
ALTER TABLE ledgers ADD COLUMN bill_wise INTEGER NOT NULL DEFAULT 0 CHECK (bill_wise IN (0,1));
ALTER TABLE ledgers ADD COLUMN credit_days INTEGER NOT NULL DEFAULT 0 CHECK (credit_days >= 0);

-- Existing party ledgers become bill-wise (as new ones do by default).
UPDATE ledgers SET bill_wise = 1 WHERE group_id IN (
    WITH RECURSIVE parties(id) AS (
        SELECT id FROM account_groups WHERE name IN ('Sundry Debtors','Sundry Creditors')
        UNION SELECT g.id FROM account_groups g JOIN parties p ON g.parent_id = p.id)
    SELECT id FROM parties);

CREATE TABLE bill_allocations (
    id         INTEGER PRIMARY KEY,
    voucher_id INTEGER NOT NULL REFERENCES vouchers(id),
    line_no    INTEGER NOT NULL,
    ledger_id  INTEGER NOT NULL REFERENCES ledgers(id),
    ref_type   TEXT NOT NULL CHECK (ref_type IN ('New','Agst','Advance','OnAccount')),
    bill_name  TEXT NOT NULL DEFAULT '',
    amount     INTEGER NOT NULL CHECK (amount <> 0),
    due_date   TEXT
);
CREATE INDEX bill_allocations_ledger ON bill_allocations(ledger_id, bill_name COLLATE NOCASE);
CREATE INDEX bill_allocations_voucher ON bill_allocations(voucher_id);

CREATE TABLE users (
    id            INTEGER PRIMARY KEY,
    username      TEXT NOT NULL UNIQUE COLLATE NOCASE CHECK (length(trim(username)) > 0),
    password_hash TEXT NOT NULL,
    role          TEXT NOT NULL CHECK (role IN ('Owner','Accountant','DataEntry','Viewer')),
    active        INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0,1)),
    created_at    TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE login_history (
    id       INTEGER PRIMARY KEY,
    at       TEXT NOT NULL DEFAULT (datetime('now')),
    username TEXT NOT NULL,
    success  INTEGER NOT NULL
);

ALTER TABLE audit_log ADD COLUMN username TEXT NOT NULL DEFAULT '';
