-- One SQLite file per company: physical isolation between companies.
-- Money columns are INTEGER paise, signed: + Debit / - Credit.

CREATE TABLE company (
    id           INTEGER PRIMARY KEY CHECK (id = 1),
    name         TEXT NOT NULL CHECK (length(trim(name)) > 0),
    mailing_name TEXT NOT NULL DEFAULT '',
    address      TEXT NOT NULL DEFAULT '',
    state_code   TEXT NOT NULL DEFAULT '',
    country      TEXT NOT NULL DEFAULT 'India',
    gstin        TEXT NOT NULL DEFAULT '',
    pan          TEXT NOT NULL DEFAULT '',
    email        TEXT NOT NULL DEFAULT '',
    phone        TEXT NOT NULL DEFAULT '',
    fy_start     TEXT NOT NULL,
    books_from   TEXT NOT NULL,
    currency     TEXT NOT NULL DEFAULT 'INR',
    created_at   TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE account_groups (
    id                   INTEGER PRIMARY KEY,
    name                 TEXT NOT NULL UNIQUE COLLATE NOCASE CHECK (length(trim(name)) > 0),
    parent_id            INTEGER REFERENCES account_groups(id),
    nature               TEXT NOT NULL CHECK (nature IN ('Assets','Liabilities','Income','Expenses')),
    affects_gross_profit INTEGER NOT NULL DEFAULT 0 CHECK (affects_gross_profit IN (0,1)),
    reserved             INTEGER NOT NULL DEFAULT 0 CHECK (reserved IN (0,1))
);

CREATE TABLE ledgers (
    id         INTEGER PRIMARY KEY,
    name       TEXT NOT NULL UNIQUE COLLATE NOCASE CHECK (length(trim(name)) > 0),
    alias      TEXT NOT NULL DEFAULT '',
    group_id   INTEGER NOT NULL REFERENCES account_groups(id),
    opening    INTEGER NOT NULL DEFAULT 0,
    gstin      TEXT NOT NULL DEFAULT '',
    state_code TEXT NOT NULL DEFAULT '',
    tax_type   TEXT CHECK (tax_type IN ('CGST','SGST','IGST','CESS')),
    address    TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL DEFAULT (datetime('now'))
);
CREATE INDEX ledgers_group ON ledgers(group_id);

CREATE TABLE voucher_types (
    id          INTEGER PRIMARY KEY,
    name        TEXT NOT NULL UNIQUE COLLATE NOCASE,
    base_type   TEXT NOT NULL,
    prefix      TEXT NOT NULL DEFAULT '',
    suffix      TEXT NOT NULL DEFAULT '',
    next_number INTEGER NOT NULL DEFAULT 1 CHECK (next_number > 0),
    reserved    INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE vouchers (
    id               INTEGER PRIMARY KEY,
    voucher_type_id  INTEGER NOT NULL REFERENCES voucher_types(id),
    number           TEXT NOT NULL,
    date             TEXT NOT NULL CHECK (date GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'),
    reference        TEXT NOT NULL DEFAULT '',
    narration        TEXT NOT NULL DEFAULT '',
    party_ledger_id  INTEGER REFERENCES ledgers(id),
    place_of_supply  TEXT NOT NULL DEFAULT '',
    is_invoice       INTEGER NOT NULL DEFAULT 0,
    in_books         INTEGER NOT NULL DEFAULT 1,
    cancelled        INTEGER NOT NULL DEFAULT 0,
    source_ref       TEXT,
    created_at       TEXT NOT NULL DEFAULT (datetime('now')),
    updated_at       TEXT NOT NULL DEFAULT (datetime('now'))
);
CREATE INDEX vouchers_date ON vouchers(date);
CREATE UNIQUE INDEX vouchers_source_ref ON vouchers(source_ref) WHERE source_ref IS NOT NULL;

CREATE TABLE journal_lines (
    id         INTEGER PRIMARY KEY,
    voucher_id INTEGER NOT NULL REFERENCES vouchers(id),
    line_no    INTEGER NOT NULL,
    ledger_id  INTEGER NOT NULL REFERENCES ledgers(id),
    amount     INTEGER NOT NULL CHECK (amount <> 0)
);
CREATE INDEX journal_lines_ledger ON journal_lines(ledger_id);
CREATE INDEX journal_lines_voucher ON journal_lines(voucher_id);

CREATE TABLE gst_lines (
    id         INTEGER PRIMARY KEY,
    voucher_id INTEGER NOT NULL REFERENCES vouchers(id),
    ledger_id  INTEGER NOT NULL REFERENCES ledgers(id),
    taxable    INTEGER NOT NULL,
    rate_bp    INTEGER NOT NULL,
    cess_bp    INTEGER NOT NULL DEFAULT 0,
    cgst       INTEGER NOT NULL DEFAULT 0,
    sgst       INTEGER NOT NULL DEFAULT 0,
    igst       INTEGER NOT NULL DEFAULT 0,
    cess       INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX gst_lines_voucher ON gst_lines(voucher_id);

CREATE TABLE audit_log (
    id        INTEGER PRIMARY KEY,
    at        TEXT NOT NULL DEFAULT (datetime('now')),
    action    TEXT NOT NULL,
    entity    TEXT NOT NULL,
    entity_id INTEGER,
    detail    TEXT NOT NULL DEFAULT ''
);

CREATE TABLE import_jobs (
    id      INTEGER PRIMARY KEY,
    at      TEXT NOT NULL DEFAULT (datetime('now')),
    source  TEXT NOT NULL,
    status  TEXT NOT NULL,
    summary TEXT NOT NULL
);

CREATE TABLE backup_history (
    id       INTEGER PRIMARY KEY,
    at       TEXT NOT NULL DEFAULT (datetime('now')),
    path     TEXT NOT NULL,
    verified INTEGER NOT NULL
);
