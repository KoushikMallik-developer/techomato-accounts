# Tally compatibility matrix

Only the bundled synthetic fixture (`crates/migration/tests/fixtures/tally_sample.xml`,
written to the documented XML Data Interchange structure) has been tested. **No real export
from any Tally release has been tested yet**, so no release is marked supported.

| Release | Export format | Entities | Reconciliation | Status | Last tested |
|---|---|---|---|---|---|
| Tally.ERP 9 (2011–final) | XML | groups, ledgers, vouchers, bills, units, stock groups, godowns, stock items, item lines | ledger closing, stock closing qty/value (if exported) | untested | — |
| TallyPrime 1.x–7.x | XML | groups, ledgers, vouchers, bills, units, stock groups, godowns, stock items, item lines | ledger closing, stock closing qty/value (if exported) | untested | — |
| TallyPrime JSON export | JSON | — | — | not implemented | — |
| Tally 9 / 7.2 and older | — | — | — | not implemented | — |

To add a row: export a test company from that release, import it, compare the Trial Balance
with Tally for the same period, record results here, and add the (anonymised) export as a test
fixture.
