-- Section 17(5): purchases booked to a blocked ledger carry no input tax credit.
ALTER TABLE ledgers ADD COLUMN itc_blocked INTEGER NOT NULL DEFAULT 0;
