-- Payroll: employees, monthly runs and the per-employee lines of each run (the payslip data).
-- A run posts one Journal voucher; the lines keep how its amounts were worked out.
CREATE TABLE employees (
    id            INTEGER PRIMARY KEY,
    name          TEXT NOT NULL UNIQUE COLLATE NOCASE,
    monthly_gross INTEGER NOT NULL CHECK (monthly_gross >= 0),
    deduction_bp  INTEGER NOT NULL DEFAULT 0 CHECK (deduction_bp BETWEEN 0 AND 10000),
    active        INTEGER NOT NULL DEFAULT 1
);
CREATE TABLE payroll_runs (
    month      TEXT PRIMARY KEY CHECK (month GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]'),
    voucher_id INTEGER NOT NULL REFERENCES vouchers(id),
    created_by TEXT NOT NULL DEFAULT ''
);
CREATE TABLE payroll_lines (
    month       TEXT NOT NULL REFERENCES payroll_runs(month) ON DELETE CASCADE,
    employee_id INTEGER NOT NULL REFERENCES employees(id),
    unpaid_days INTEGER NOT NULL DEFAULT 0,
    gross       INTEGER NOT NULL,
    deduction   INTEGER NOT NULL,
    PRIMARY KEY (month, employee_id)
);
