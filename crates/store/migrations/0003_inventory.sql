-- Inventory. Quantities are INTEGER thousandths of a unit; rates and values are paise.
CREATE TABLE units (
    id       INTEGER PRIMARY KEY,
    symbol   TEXT NOT NULL UNIQUE COLLATE NOCASE CHECK (length(trim(symbol)) > 0),
    name     TEXT NOT NULL DEFAULT '',
    decimals INTEGER NOT NULL DEFAULT 0 CHECK (decimals BETWEEN 0 AND 3)
);

CREATE TABLE stock_groups (
    id        INTEGER PRIMARY KEY,
    name      TEXT NOT NULL UNIQUE COLLATE NOCASE CHECK (length(trim(name)) > 0),
    parent_id INTEGER REFERENCES stock_groups(id)
);

CREATE TABLE godowns (
    id        INTEGER PRIMARY KEY,
    name      TEXT NOT NULL UNIQUE COLLATE NOCASE CHECK (length(trim(name)) > 0),
    parent_id INTEGER REFERENCES godowns(id)
);
INSERT INTO godowns (id, name) VALUES (1, 'Main Location');

CREATE TABLE stock_items (
    id            INTEGER PRIMARY KEY,
    name          TEXT NOT NULL UNIQUE COLLATE NOCASE CHECK (length(trim(name)) > 0),
    group_id      INTEGER REFERENCES stock_groups(id),
    unit_id       INTEGER NOT NULL REFERENCES units(id),
    hsn           TEXT NOT NULL DEFAULT '',
    gst_rate_bp   INTEGER NOT NULL DEFAULT 0 CHECK (gst_rate_bp BETWEEN 0 AND 10000),
    valuation     TEXT NOT NULL DEFAULT 'Avg' CHECK (valuation IN ('Avg','FIFO')),
    reorder_level INTEGER NOT NULL DEFAULT 0 CHECK (reorder_level >= 0),
    -- Opening stock, held in Main Location.
    opening_qty   INTEGER NOT NULL DEFAULT 0,
    opening_value INTEGER NOT NULL DEFAULT 0
);

-- Item lines of vouchers. qty: + inward / - outward. amount: positive value of the line.
CREATE TABLE inventory_lines (
    id         INTEGER PRIMARY KEY,
    voucher_id INTEGER NOT NULL REFERENCES vouchers(id),
    line_no    INTEGER NOT NULL,
    item_id    INTEGER NOT NULL REFERENCES stock_items(id),
    godown_id  INTEGER NOT NULL REFERENCES godowns(id),
    qty        INTEGER NOT NULL CHECK (qty <> 0),
    rate       INTEGER NOT NULL CHECK (rate >= 0),
    amount     INTEGER NOT NULL CHECK (amount >= 0),
    ledger_id  INTEGER REFERENCES ledgers(id)
);
CREATE INDEX inventory_lines_item ON inventory_lines(item_id);
CREATE INDEX inventory_lines_voucher ON inventory_lines(voucher_id);

-- HSN summary: tie GST lines to the stock item they came from.
ALTER TABLE gst_lines ADD COLUMN item_id INTEGER REFERENCES stock_items(id);
ALTER TABLE gst_lines ADD COLUMN qty INTEGER;

INSERT INTO voucher_types (name, base_type, reserved)
SELECT 'Stock Journal', 'Stock Journal', 1
WHERE NOT EXISTS (SELECT 1 FROM voucher_types WHERE name = 'Stock Journal');

INSERT INTO units (symbol, name, decimals) VALUES ('Nos', 'Numbers', 0), ('Kg', 'Kilograms', 3), ('Pcs', 'Pieces', 0);
