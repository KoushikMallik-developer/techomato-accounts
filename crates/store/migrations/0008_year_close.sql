-- Closed financial years. Closing locks the books through the year end (company.lock_date)
-- and records who did it and the year's result; reopening removes the latest record.
CREATE TABLE year_closes (
    fy_end     TEXT PRIMARY KEY CHECK (fy_end GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'),
    closed_at  TEXT NOT NULL DEFAULT (datetime('now')),
    closed_by  TEXT NOT NULL DEFAULT '',
    net_profit INTEGER NOT NULL
);
