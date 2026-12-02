# Tally parity: what was observed, what is matched, what is not

Source: TallyPrime Educational Mode driven by keystrokes and screen capture (observation only; no Tally files or code used).
Test company "ABC Company" with ledgers HDFC Bank, Office Rent, Salary Expenses, Purchases, Sales, Owner Capital, Sharma Traders, Gupta Supplies, a Receipt of 5,00,000 and a Payment of 25,000.
Educational Mode limits voucher dates to the 1st, 2nd and last day of a month, so it hides some features.

## Observed screens

| Screen | Observed layout / behaviour | Our app |
|---|---|---|
| Shell | Dark top bar, light-blue title bar with company centred, right key panel with fixed slots, bottom quick-key row (Q Quit, A Accept, D Delete, X Cancel Vch, F12) | Matched (KeyPanel.tsx) |
| Gateway | MASTERS (Create, Alter, Chart of Accounts), TRANSACTIONS (Vouchers, Day Book), UTILITIES (Banking), REPORTS (Balance Sheet, P&L, Stock Summary, Ratio Analysis), Display More Reports, Dashboard, Quit; bold hotkey letters | Matched. Ratio Analysis and Dashboard shown greyed: not built. Our extra features are under Display More Reports and More Utilities |
| Create / Alter | Popup "Master Creation" with search box and "List of Masters" (Group, Ledger, Currency, Voucher Type, Stock..., GST Registration, Company GST Details, PAN/CIN) | Not matched (our MastersMenu) |
| Ledger Creation | Name, (alias), Under (group list popup), Mailing Details, Banking Details, Tax Registration, Total Opening Balance box, Opening Balance footer; Sundry parties ask "Maintain balances bill-by-bill"; expense ledgers ask Type of Ledger, GST applicability, HSN/SAC, GST rate | Not matched |
| Voucher Type Creation | Name, Select type of voucher, Abbreviation, numbering method, effective dates, narration options, Printing, Name of Class | Partly: name, base type, prefix, suffix, next number. No effective dates, narration options, printing, classes |
| Payment / Receipt / Contra | Type tag, No., date + weekday, Account, Current balance, Particulars/Amount rows with Cur Bal, total, Narration, Bank Allocations popup (Transaction Type, Inst No., Inst Date, Bank Name), Accept? Yes/No; Ctrl+H change mode | Matched except Bank Allocations popup |
| Journal | By/To rows, Debit/Credit columns | Our grid, not By/To |
| Sales / Purchase | Dispatch Details popup first, Party A/c name, Sales ledger, Name of Item table, bill details | Not matched |
| Day Book | Date, Particulars, Vch Type, Vch No., Debit Amount, Credit Amount; bottom bar Enter Alter, Space Select, A Add Vch, 2 Duplicate Vch, I Insert Vch, D Delete, X Cancel Vch | Columns matched; bottom-bar actions mostly not |
| Balance Sheet / P&L / Trial Balance | Two-sided with spaced caption, company + "as at" caption, Total row pinned | Matched visually; Trial Balance caption "Closing Balance Debit/Credit" not yet |
| Banking | RECONCILIATION (Banking Activities, Imported Bank Data), CHEQUE (Printing, Register, Post-dated Summary), OTHER REPORTS (Deposit Slip, Payment Advice) | Reordered into sections; Imported Bank Data, Deposit Slip, Payment Advice not built |
| Display More Reports | ACCOUNTING (Trial Balance, Day Book, Cash Flow, Funds Flow, Account Books, Statements of Accounts), INVENTORY, STATUTORY, EXCEPTION, Analysis & Verification | Our report list in the same popup style; Cash Flow, Funds Flow, Exception, Analysis not built |
| Ratio Analysis | Principal Groups left, Principal Ratios right (current ratio, quick ratio, debt/equity, GP %, NP %, ...) | Not built |
| Dashboard | Tiles: Sales Trend, Purchase Trend, Cash In/Out Flow, Trading Details, Assets/Liabilities, Receivables/Payables, Accounting Ratios, Inventory Details | Not built |

## Rules we keep
Nothing already in our app is removed because Educational Mode hides it. Anything not in Tally stays and is placed under the closest Tally menu.

## Build phases (work through in order; tick when done and e2e is green)

- [x] P1 Ledger and Group forms use Tally's layout (Group shows Nature of Group). Inventory master forms keep the shared Tally-styled form, not a custom layout.
- [~] P2 Dispatch Details (7 fields, stored per invoice, shown again on alteration) done and tested. Invoice header rows laid out like Tally. Not done: Tally's exact item-table layout; dispatch details are not printed on the invoice.
- [x] P3 Bank Allocations (transaction type, instrument no./date, bank name) stored per voucher; Optional (Ctrl+L, stays out of the books) and Post-Dated (Ctrl+T) toggles; Banking > Post-dated Summary, Deposit Slip, Payment Advice lists. Not done: Imported Bank Data, printed deposit slip / advice forms.
- [~] P4 Ratio Analysis, Cash Flow, Funds Flow, Exception Reports (Negative Ledgers, Negative Stock) built and tested. Not done: Analysis & Verification group; Tally layout for Ledger vouchers, Outstandings, GST, Stock, Cost Centre.
- [~] P5 Voucher Type create/alter, F10 Other Vouchers, Day Book Add, Duplicate (2), Insert (I, same date) and Delete (D = cancel, nothing is erased). Alter lists are a name picker, as in Tally. Not done: Chart of Accounts and Company create/alter keep our layout.
- [~] P6 Dashboard: summary tiles plus Sales, Purchase and Cash In/Out monthly bars. Not done: Accounting Ratios and Inventory Details tiles.
- [~] P7 Installer rebuilt, e2e suite green. Manual checklist (docs/MANUAL_TESTS.md) not run.

## Second survey: nested menus (observed in TallyPrime EDU, ABC Company)

| Tally menu | Contents | Our app |
|---|---|---|
| Display More Reports | ACCOUNTING: Trial Balance, Day Book, Cash Flow, Funds Flow, Account Books, Statements of Accounts. INVENTORY: Inventory Books, Statements of Inventory. STATUTORY: Statutory Reports. EXCEPTION: Exception Reports, Analysis & Verification | Same grouping and nesting (screens/MoreReports.tsx). Analysis & Verification not built |
| Account Books | SUMMARY: Cash/Bank Book(s), Ledger, Group Summary, Group Vouchers. REGISTERS: Contra, Payment, Receipt, Sales, Purchase, Journal, Debit Note, Credit Note. Voucher Clarification | Built except Group Vouchers and Voucher Clarification. Registers list months with voucher counts; Enter opens that month's vouchers |
| Statements of Accounts | Outstandings, Statistics | Built; our extras (Cost Centre Summary, Foreign Currency Position, Budgets, Payroll) sit here too |
| Inventory Books | SUMMARY: Stock Item, Godowns, Stock Group Summary, Stock Category Summary. REGISTERS: Stock Transfer Journal, Physical Stock | Our Inventory menu (Stock Summary, Godown Summary, Manufacturing, Reorder). Stock Group/Category Summary and the two registers not built |
| Statements of Inventory | Stock Query, Movement Analysis, Ageing Analysis, Cost Estimation | Only Reorder Status. Rest not built |
| Statutory Reports | GST Reports, MSME Reports | GST Reports only |
| Exception Reports | Optional / Cancelled / Post-Dated Vouchers; Negative Ledgers, Negative Stock, Overdue Receivables, Overdue Payables | All built and tested |
| Analysis & Verification | Data Analysis (15 checks), Voucher Verification | Not built |
| Funds Flow | Sources/Applications by month, working-capital table below | Sources/Applications for the period; no monthly drill, no working-capital table |
| Top bar K / Y / O | Company (Create, Alter, Change, Select, Shut, Features, Security), Data (Backup & Restore, Repair, Configuration), Import (Masters, Transactions, Bank Statement...) | Popup menus with the same grouping, wired to what exists (Create/Alter/Change/Shut company, Features, Security; Backup & Restore, Configuration; Tally import) |
| Master Creation | Accounting (Group, Ledger, Currency, Voucher Type), Inventory (Stock Group, Stock Category, Stock Item, Unit, Godown), Statutory (GST Registration, GST Classification), Statutory Details (Company GST Details, PAN/CIN) | Same plus our extras; no Stock Category, GST Registration/Classification |
| F11 Features | Accounting (Maintain Accounts, Bill-wise entry), Inventory (Maintain Inventory, Integrate), Taxation (GST, TDS) | Company Alteration has our own feature switches |

Not driven in Tally this round: Dashboard drill-downs, Banking sub-screens, Payroll/Budget (not in EDU), printing. Tally was run with ABC Company (HDFC Bank, Office Rent, Owner Capital; one receipt of 5,00,000 and one payment of 25,000), so reports were seen with little data.

## Status after the third pass
Built and tested: Inventory Books (Stock Item, Godowns, Stock Summary, Stock Group Summary, Stock Journal Register), Statements of Inventory (Stock Query, Movement Analysis, Cost Estimation from bills of material, Reorder Status), Analysis & Verification > Data Analysis (Verification of Balances, Pending Advances, Repeated Transactions, Cash Withdrawals/Deposits to Bank, Transactions on Holiday, Highest and Lowest Value Transactions), Account Books > Group Vouchers, Funds Flow working-capital table, Dashboard Accounting Ratios and Inventory Details tiles, dispatch details on the printed invoice.

Not built (no honest data or a large schema change behind them): Stock Category and Stock Category Summary, GST Registration/Classification masters, MSME Reports, Physical Stock Register, Ageing Analysis, Voucher Verification and Voucher Clarification, the other 10 Data Analysis checks (chart/stock verification, stale cheques, RSF, fixed assets, inter-bank, periodic payments, analytical procedures, pending documents), order and delivery/receipt-note voucher types, voucher type effective dates/classes/printing options, Imported Bank Data, monthly drill on Funds Flow, Tally's own layout for Chart of Accounts, Company forms, inventory master forms, Outstandings, GST, Stock and Cost Centre reports.
