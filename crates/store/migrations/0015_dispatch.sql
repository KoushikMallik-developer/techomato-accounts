-- Tally's Dispatch Details and bill details on a sales/purchase invoice.
CREATE TABLE voucher_dispatch (
    voucher_id        INTEGER PRIMARY KEY REFERENCES vouchers(id),
    delivery_note     TEXT NOT NULL DEFAULT '',
    dispatch_doc      TEXT NOT NULL DEFAULT '',
    dispatch_through  TEXT NOT NULL DEFAULT '',
    destination       TEXT NOT NULL DEFAULT '',
    vehicle_no        TEXT NOT NULL DEFAULT '',
    order_no          TEXT NOT NULL DEFAULT '',
    terms             TEXT NOT NULL DEFAULT ''
);
