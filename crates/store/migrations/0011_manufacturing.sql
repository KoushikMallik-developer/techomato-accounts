-- Bills of material: one recipe per finished item. Quantities are thousandths of a unit.
-- output_qty is how much of the finished item one recipe batch makes.
CREATE TABLE boms (
    finished_item_id INTEGER PRIMARY KEY REFERENCES stock_items(id),
    output_qty       INTEGER NOT NULL CHECK (output_qty > 0)
);
CREATE TABLE bom_components (
    finished_item_id INTEGER NOT NULL REFERENCES boms(finished_item_id) ON DELETE CASCADE,
    item_id          INTEGER NOT NULL REFERENCES stock_items(id),
    qty              INTEGER NOT NULL CHECK (qty > 0),
    PRIMARY KEY (finished_item_id, item_id)
);
