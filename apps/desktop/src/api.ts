// Typed wrappers over the Rust commands. All amounts are integer paise (+ Dr / - Cr).
import { invoke } from "@tauri-apps/api/core";

export interface CompanyInfo {
  name: string; mailing_name: string; address: string; state_code: string; country: string;
  gstin: string; pan: string; email: string; phone: string; fy_start: string; books_from: string; currency: string;
}
export interface CompanySummary { path: string; name: string; fy_start: string }
export interface Group { id: number; name: string; parent_id: number | null; nature: string; affects_gross_profit: boolean; reserved: boolean }
export interface Ledger {
  id: number; name: string; alias: string; group_id: number; group_name: string; opening: number;
  gstin: string; state_code: string; tax_type: string | null; address: string;
  bill_wise: boolean; credit_days: number; tax_nature: TaxNature; currency_id: number | null; itc_blocked: boolean; itc_use: "Taxable" | "Exempt" | "Common";
}
export interface LedgerInput {
  id: number | null; name: string; alias: string; group_id: number; opening: number;
  gstin: string; state_code: string; tax_type: string | null; address: string;
  bill_wise: boolean | null; credit_days: number; tax_nature: TaxNature; currency_id: number | null; itc_blocked: boolean; itc_use: "Taxable" | "Exempt" | "Common";
}
export type TaxNature = "Taxable" | "Exempt" | "NilRated" | "NonGst";
export type SupplyKind = "Regular" | "ExportWithTax" | "ExportLut" | "SezWithTax" | "SezLut";
export interface GstRate { id: number | null; hsn: string; description: string; rate_bp: number; cess_bp: number; effective_from: string }
export interface TaxSplit { cgst: number; sgst: number; igst: number; cess: number }
export interface Utilisation { from_igst: TaxSplit; from_cgst: TaxSplit; from_sgst: TaxSplit; from_cess: TaxSplit; cash: TaxSplit; carry_forward: TaxSplit }
export interface B2csRow { place_of_supply: string; inter_state: boolean; rate_bp: number; totals: TaxTotals }
export interface NilRow { description: string; code: string; exempt: number; nil_rated: number; non_gst: number }
export interface Gstr1 { b2b: GstRow[]; b2cl: GstRow[]; b2cs: B2csRow[]; exp: GstRow[]; notes: GstRow[]; nil: NilRow[]; hsn: HsnRow[] }
export interface Gstr3b {
  outward_taxable: TaxTotals; outward_zero_rated: TaxTotals; outward_nil_exempt: number; inward_reverse_charge: TaxTotals;
  outward_non_gst: number; outward_reverse_charge: TaxTotals; itc_reverse_charge: TaxTotals; itc_other: TaxTotals; itc_blocked: TaxTotals; itc_reversed: TaxTotals; itc_net: TaxTotals;
  inward_exempt_inter: number; inward_exempt_intra: number; inward_non_gst_inter: number; inward_non_gst_intra: number;
  payment: Utilisation; reverse_charge_cash: TaxSplit;
}
export type RefType = "New" | "Agst" | "Advance" | "OnAccount";
export interface Allocation { ref_type: RefType; name: string; amount: number; due_date: string | null }
export interface LineBills { line: number; allocations: Allocation[] }
export interface OpenBill {
  ledger_id: number; name: string; date: string; due_date: string | null; pending: number;
  voucher_id: number | null; age_days: number; overdue_days: number;
}
export interface OutstandingRow {
  ledger_id: number; ledger: string; name: string; date: string; due_date: string | null; pending: number;
  age_days: number; overdue_days: number; bucket: string; voucher_id: number | null;
}
export interface Unit { id: number; symbol: string; name: string; decimals: number; uqc: string }
export interface NamedNode { id: number; name: string; parent_id: number | null }
export interface StockItem {
  id: number; name: string; group_id: number | null; group_name: string | null; unit_id: number; unit: string; unit_decimals: number;
  hsn: string; gst_rate_bp: number; valuation: "Avg" | "FIFO"; reorder_level: number; opening_qty: number; opening_value: number; tax_nature: TaxNature;
}
export interface StockItemInput {
  id: number | null; name: string; group_id: number | null; unit_id: number; hsn: string; gst_rate_bp: number;
  valuation: "Avg" | "FIFO"; reorder_level: number; opening_qty: number; opening_value: number; tax_nature: TaxNature;
}
/** Invoices: positive qty + sales/purchase ledger. Stock Journal: signed qty (+ in / - out). */
export interface StockLine { item_id: number; godown_id: number; qty: number; rate: number; ledger_id: number | null; gst_rate_bp: number | null }
export interface Valuation { qty: number; value: number }
export interface StockSummaryRow {
  item_id: number; name: string; group: string; unit: string; unit_decimals: number; opening: Valuation;
  inward_qty: number; inward_value: number; outward_qty: number; closing: Valuation; reorder_level: number;
}
export interface ItemVoucherRow { voucher_id: number; date: string; voucher_type: string; number: string; party: string; godown: string; qty: number; rate: number; amount: number }
export interface GodownStock { godown_id: number; godown: string; item_id: number; item: string; unit: string; qty: number }
export interface HsnRow { hsn: string; unit: string; qty: number; rate_bp: number; taxable: number; igst: number; cgst: number; sgst: number; cess: number }
export type Perm = "ManageUsers" | "ManageCompany" | "Masters" | "VoucherCreate" | "VoucherAlter" | "Reports" | "Backup" | "Restore" | "Import" | "AuditLog";
export type Role = "Owner" | "Accountant" | "DataEntry" | "Viewer";
export interface User { id: number; username: string; role: Role; active: boolean }
export interface Session { security: boolean; user: User | null; permissions: Perm[] }
export interface VoucherType { id: number; name: string; base_type: string; prefix: string; suffix: string; next_number: number }
export interface Line { ledger_id: number; amount: number }
export interface InvoiceItem { ledger_id: number; taxable: number; rate_bp: number; cess_bp: number }
export interface BankInstrument { voucher_id: number; date: string; number: string; voucher_type: string; txn_type: string; inst_no: string; inst_date: string | null; bank_name: string; post_dated: boolean; amount: number; particulars: string }
export interface BankDetail { txn_type: string; inst_no: string; inst_date: string | null; bank_name: string }
export interface Dispatch { delivery_note: string; dispatch_doc: string; dispatch_through: string; destination: string; vehicle_no: string; order_no: string; terms: string }
export const NO_DISPATCH: Dispatch = { delivery_note: "", dispatch_doc: "", dispatch_through: "", destination: "", vehicle_no: "", order_no: "", terms: "" };
export interface VoucherExtra { optional: boolean; post_dated: boolean; bank: BankDetail | null; dispatch: Dispatch | null }
export const TXN_TYPES = ["Cheque", "e-Fund Transfer", "Card/ATM", "Cash", "Others"];
export interface VoucherInput {
  id: number | null; voucher_type_id: number; number: string; date: string; reference: string; narration: string;
  extra: VoucherExtra;
  lines: Line[];
  invoice: { party_ledger_id: number; items: InvoiceItem[]; place_of_supply: string; reverse_charge: boolean; supply_kind: SupplyKind } | null;
  bills: LineBills[];
  stock: StockLine[];
  cost: CostAlloc[];
  forex: LineForex[];
}
export interface GstLine { ledger_id: number; taxable: number; rate_bp: number; cess_bp: number; cgst: number; sgst: number; igst: number; cess: number }
export interface VoucherDetail {
  id: number; voucher_type_id: number; voucher_type: string; base_type: string; number: string; date: string;
  reference: string; narration: string; party_ledger_id: number | null; place_of_supply: string;
  is_invoice: boolean; reverse_charge: boolean; supply_kind: SupplyKind; cancelled: boolean; extra: VoucherExtra; lines: Line[]; gst: GstLine[]; bills: LineBills[]; stock: StockLine[]; cost: CostAlloc[]; forex: LineForex[];
}
export interface DayBookRow {
  id: number; date: string; voucher_type: string; base_type: string; number: string; particulars: string;
  narration: string; amount: number; cancelled: boolean; optional: boolean; post_dated: boolean;
}
export interface Bal { opening: number; debit: number; credit: number; closing: number }
export interface Row { kind: "group" | "ledger"; id: number; name: string; bal: Bal }
export interface Item { group_id: number | null; name: string; amount: number }
export interface ProfitAndLoss {
  trading_debit: Item[]; trading_credit: Item[]; gross_profit: number;
  indirect_debit: Item[]; indirect_credit: Item[]; net_profit: number;
}
export interface BalanceSheet { liabilities: Item[]; assets: Item[]; total_liabilities: number; total_assets: number }
export interface LedgerReport {
  ledger: string; opening: number; total_debit: number; total_credit: number; closing: number;
  rows: { voucher_id: number; date: string; voucher_type: string; number: string; particulars: string; debit: number; credit: number }[];
}
export interface GstRow {
  voucher_id: number; date: string; number: string; base_type: string; party: string; gstin: string;
  place_of_supply: string; reverse_charge: boolean; supply_kind: SupplyKind; rate_bp: number; invoice_value: number;
  taxable: number; cgst: number; sgst: number; igst: number; cess: number;
}
export interface TaxTotals { taxable: number; cgst: number; sgst: number; igst: number; cess: number }
export interface AuditEntry { id: number; at: string; action: string; entity: string; entity_id: number | null; detail: string; username: string }
export interface Installation { path: string; product: string; data_dirs: string[]; companies: string[]; exports: string[] }
export interface ImportPlan {
  groups_new: number; groups_existing: number; ledgers_new: number; ledgers_existing: number;
  vouchers_valid: number; vouchers_duplicate: number; vouchers_skipped_cancelled: number;
  voucher_types_new: string[]; financial_years: string[]; gst_parties: number;
  units_new: number; stock_groups_new: number; godowns_new: number; items_new: number; items_existing: number; stock_lines: number;
  unsupported: [string, number][]; errors: string[]; warnings: string[];
}
export interface StockMismatch { item: string; source_qty: number; imported_qty: number; source_value: number | null; imported_value: number }
export interface ImportReport {
  plan: ImportPlan; vouchers_imported: number; ledgers_verified: number;
  mismatches: { ledger: string; source_closing: number; imported_closing: number }[];
  items_verified: number; stock_mismatches: StockMismatch[]; value_differences: StockMismatch[];
  status: "reconciled" | "discrepancies" | "unverified"; message: string;
}

const call = <T>(cmd: string, args?: Record<string, unknown>) => invoke<T>(cmd, args);

export const api = {
  appInfo: () => call<{ version: string; data_dir: string; companies_dir: string }>("app_info"),
  listCompanies: () => call<{ companies: CompanySummary[]; unreadable: string[]; open: string | null }>("list_companies"),
  createCompany: (info: CompanyInfo) => call<CompanyInfo>("create_company", { info }),
  openCompany: (path: string) => call<{ info: CompanyInfo; needs_login: boolean }>("open_company", { path }),
  session: () => call<Session>("session"),
  login: (username: string, password: string) => call<Session>("login", { username, password }),
  logout: () => call<Session>("logout"),
  users: () => call<User[]>("users"),
  saveUser: (input: { id: number | null; username: string; role: Role; password: string; active: boolean }) => call<Session>("save_user", { input }),
  changePassword: (old: string, newPassword: string) => call<void>("change_password", { old, new: newPassword }),
  loginHistory: () => call<[string, string, boolean][]>("login_history"),
  pendingBills: (ledgerId: number, asOf: string, excludeVoucher: number | null) => call<OpenBill[]>("pending_bills", { ledgerId, asOf, excludeVoucher }),
  suggestBills: (ledgerId: number, amount: number, asOf: string, excludeVoucher: number | null) => call<Allocation[]>("suggest_bills", { ledgerId, amount, asOf, excludeVoucher }),
  outstanding: (receivables: boolean, asOf: string) => call<OutstandingRow[]>("outstanding", { receivables, asOf }),
  closeCompany: () => call<void>("close_company"),
  companyInfo: () => call<CompanyInfo>("company_info"),
  updateCompany: (info: CompanyInfo) => call<void>("update_company", { info }),
  gstStates: () => call<[string, string][]>("gst_states"),
  groups: () => call<Group[]>("groups"),
  saveGroup: (id: number | null, name: string, parentId: number) => call<number>("save_group", { id, name, parentId }),
  deleteGroup: (id: number) => call<void>("delete_group", { id }),
  ledgers: () => call<Ledger[]>("ledgers"),
  saveLedger: (input: LedgerInput) => call<number>("save_ledger", { input }),
  deleteLedger: (id: number) => call<void>("delete_ledger", { id }),
  voucherTypes: () => call<VoucherType[]>("voucher_types"),
  saveVoucherType: (id: number | null, name: string, baseType: string, prefix: string, suffix: string, nextNumber: number) => call<number>("save_voucher_type", { id, name, baseType, prefix, suffix, nextNumber }),
  saveVoucher: (input: VoucherInput) => call<number>("save_voucher", { input }),
  voucher: (id: number) => call<VoucherDetail>("voucher", { id }),
  cancelVoucher: (id: number, reason: string) => call<void>("cancel_voucher", { id, reason }),
  dayBook: (from: string, to: string, voucherType: number | null = null) => call<DayBookRow[]>("day_book", { from, to, voucherType }),
  trialBalance: (from: string, to: string, group: number | null) => call<Row[]>("trial_balance", { from, to, group }),
  profitAndLoss: (from: string, to: string) => call<ProfitAndLoss>("profit_and_loss", { from, to }),
  balanceSheet: (from: string, to: string) => call<BalanceSheet>("balance_sheet", { from, to }),
  ledgerReport: (ledgerId: number, from: string, to: string) => call<LedgerReport>("ledger_report", { ledgerId, from, to }),
  gstr1: (from: string, to: string) => call<Gstr1>("gstr1", { from, to }),
  gstr1Json: (from: string, to: string) => call<{ json: string; warnings: string[] }>("gstr1_json", { from, to }),
  boms: () => call<Bom[]>("boms"),
  saveBom: (finished: number, outputQty: number, components: BomComponent[]) => call<void>("save_bom", { finished, outputQty, components }),
  deleteBom: (finished: number) => call<void>("delete_bom", { finished }),
  produce: (finished: number, qty: number, date: string, godown: number) => call<number>("produce", { finished, qty, date, godown }),
  employees: () => call<Employee[]>("employees"),
  saveEmployee: (employee: EmployeeInput) => call<number>("save_employee", { employee }),
  payrollRuns: () => call<PayrollRun[]>("payroll_runs"),
  payrollLines: (month: string) => call<PayrollLine[]>("payroll_lines", { month }),
  runPayroll: (month: string, expense: number, payable: number, deductions: number, unpaid: [number, number][]) =>
    call<number>("run_payroll", { month, expense, payable, deductions, unpaid }),
  saveBudget: (ledgerId: number, date: string, amount: number) => call<void>("save_budget", { ledgerId, date, amount }),
  budgetReport: (date: string) => call<BudgetRow[]>("budget_report", { date }),
  financialYears: () => call<FinancialYear[]>("financial_years"),
  closeChecklist: (fyEnd: string) => call<string[]>("close_checklist", { fyEnd }),
  closeYear: (fyEnd: string) => call<void>("close_year", { fyEnd }),
  reopenYear: (fyEnd: string) => call<void>("reopen_year", { fyEnd }),
  costCentres: () => call<CostCentre[]>("cost_centres"),
  saveCostCentre: (id: number | null, name: string, parentId: number | null) => call<number>("save_cost_centre", { id, name, parentId }),
  deleteCostCentre: (id: number) => call<void>("delete_cost_centre", { id }),
  costCentreSummary: (from: string, to: string) => call<CostRow[]>("cost_centre_summary", { from, to }),
  costCentreBreakup: (id: number, from: string, to: string) => call<[string, number, number][]>("cost_centre_breakup", { id, from, to }),
  currencies: () => call<Currency[]>("currencies"),
  saveCurrency: (input: Currency) => call<number>("save_currency", { input }),
  exchangeRates: (currencyId: number) => call<ExchangeRate[]>("exchange_rates", { currencyId }),
  saveExchangeRate: (input: ExchangeRate) => call<void>("save_exchange_rate", { input }),
  rateOn: (currencyId: number, date: string) => call<number | null>("rate_on", { currencyId, date }),
  forexPosition: (asOf: string) => call<ForexRow[]>("forex_position", { asOf }),
  readLogo: (path: string) => call<string>("read_logo", { path }),
  exportPdf: (path: string) => call<void>("export_pdf", { path }),
  amountWords: (paise: number) => call<string>("amount_words", { paise }),
  voucherDocument: (voucherId: number) => call<VoucherDoc>("voucher_document", { voucherId }),
  invoiceDocument: (voucherId: number) => call<InvoiceDoc>("invoice_document", { voucherId }),
  printSettings: () => call<PrintSettings>("print_settings"),
  savePrintSettings: (input: PrintSettings) => call<void>("save_print_settings", { input }),
  bankLedgers: () => call<[number, string][]>("bank_ledgers"),
  bankBook: (ledgerId: number, from: string, to: string) => call<BankBook>("bank_book", { ledgerId, from, to }),
  setBankDate: (voucherId: number, ledgerId: number, bankDate: string | null) => call<void>("set_bank_date", { voucherId, ledgerId, bankDate }),
  matchStatement: (ledgerId: number, path: string, days: number) => call<StatementMatch[]>("match_statement", { ledgerId, path, days }),
  groupVoucherIds: (groupId: number, from: string, to: string) => call<number[]>("group_voucher_ids", { groupId, from, to }),
  bankInstruments: (kind: string, from: string, to: string) => call<BankInstrument[]>("bank_instruments", { kind, from, to }),
  cheques: (ledgerId: number) => call<Cheque[]>("cheques", { ledgerId }),
  saveCheque: (input: Cheque) => call<number>("save_cheque", { input }),
  lockDate: () => call<string | null>("lock_date"),
  setLockDate: (date: string | null) => call<void>("set_lock_date", { date }),
  gstRates: () => call<GstRate[]>("gst_rates"),
  saveGstRate: (input: GstRate) => call<number>("save_gst_rate", { input }),
  deleteGstRate: (id: number) => call<void>("delete_gst_rate", { id }),
  gstRateForItem: (itemId: number, date: string) => call<[number, number]>("gst_rate_for_item", { itemId, date }),
  units: () => call<Unit[]>("units"),
  saveUnit: (id: number | null, symbol: string, name: string, decimals: number, uqc: string) => call<number>("save_unit", { id, symbol, name, decimals, uqc }),
  stockGroups: () => call<NamedNode[]>("stock_groups"),
  saveStockGroup: (id: number | null, name: string, parentId: number | null) => call<number>("save_stock_group", { id, name, parentId }),
  godowns: () => call<NamedNode[]>("godowns"),
  saveGodown: (id: number | null, name: string, parentId: number | null) => call<number>("save_godown", { id, name, parentId }),
  stockItems: () => call<StockItem[]>("stock_items"),
  saveStockItem: (input: StockItemInput) => call<number>("save_stock_item", { input }),
  deleteStockItem: (id: number) => call<void>("delete_stock_item", { id }),
  stockSummary: (from: string, to: string) => call<StockSummaryRow[]>("stock_summary", { from, to }),
  itemVouchers: (itemId: number, from: string, to: string) => call<ItemVoucherRow[]>("item_vouchers", { itemId, from, to }),
  godownSummary: (asOf: string) => call<GodownStock[]>("godown_summary", { asOf }),
  gstr3b: (from: string, to: string) => call<Gstr3b>("gstr3b", { from, to }),
  auditLog: () => call<AuditEntry[]>("audit_log"),
  backup: () => call<CompanySummary>("backup_company"),
  backupHistory: () => call<[string, string, boolean][]>("backup_history"),
  backupsDir: () => call<string>("backups_dir"),
  inspectBackup: (path: string) => call<CompanySummary>("inspect_backup", { path }),
  restoreBackup: (path: string) => call<{ kept: string | null; needs_login: boolean }>("restore_backup", { path }),
  writeTextFile: (path: string, content: string) => call<void>("write_text_file", { path, content }),
  detectTally: () => call<Installation[]>("detect_tally"),
  inspectTallyFolder: (path: string) => call<{ installation: Installation | null; companies: string[]; exports: string[] }>("inspect_tally_folder", { path }),
  stageTallyImport: (paths: string[]) => call<ImportPlan>("stage_tally_import", { paths }),
  commitTallyImport: () => call<ImportReport>("commit_tally_import"),
};

export const errText = (e: unknown) => (typeof e === "string" ? e : e instanceof Error ? e.message : JSON.stringify(e));

export interface BankRow { voucher_id: number; date: string; voucher_type: string; number: string; particulars: string; amount: number; bank_date: string | null }
export interface BankBook { rows: BankRow[]; balance_books: number; uncleared_deposits: number; uncleared_payments: number; balance_bank: number }
export interface StatementMatch { line: { date: string; description: string; amount: number }; voucher_id: number | null }
export interface Cheque { id: number | null; ledger_id: number; kind: "Issued" | "Received"; number: string; date: string; amount: number; party: string; status: "Pending" | "Cleared" | "Bounced" | "Cancelled"; voucher_id: number | null }

export interface PrintSettings { logo: string; invoice_terms: string; bank_details: string; invoice_footer: string; invoice_template: "A4" | "A5" | "Thermal" }
export interface DocLine { description: string; hsn: string; qty: number; unit: string; rate: number; amount: number; gst_rate_bp: number }
export interface TaxSlab { rate_bp: number; taxable: number; cgst: number; sgst: number; igst: number; cess: number }
export interface InvoiceDoc {
  title: string; company_name: string; company_address: string; company_gstin: string; company_state: string; company_phone: string; company_email: string;
  settings: PrintSettings; number: string; date: string; reference: string; narration: string;
  party: { name: string; address: string; gstin: string; state_code: string } | null;
  place_of_supply: string; reverse_charge: boolean; cancelled: boolean;
  lines: DocLine[]; slabs: TaxSlab[]; taxable: number; tax: number; other: number; total: number; words: string; dispatch: Dispatch | null;
}

export interface CostCentre { id: number; name: string; parent_id: number | null }
export interface CostAlloc { line: number; cost_centre_id: number; amount: number }
export interface CostRow { id: number; path: string; debit: number; credit: number }
export interface Currency { id: number | null; symbol: string; name: string; decimals: number }
export interface ExchangeRate { currency_id: number; date: string; rate_e4: number }
export interface LineForex { line: number; amount: number; rate_e4: number }
export interface ForexRow { ledger: string; symbol: string; fc_balance: number; book_inr: number; rate_e4: number | null; revalued_inr: number | null; difference: number | null }
export interface FinancialYear { start: string; end: string; vouchers: number; net_profit: number; closed: boolean; closed_by: string; closed_at: string }
export interface BudgetRow { ledger_id: number; name: string; nature: string; budget: number; actual: number }
export interface Employee { id: number; name: string; monthly_gross: number; deduction_bp: number; active: boolean }
export type EmployeeInput = Omit<Employee, "id"> & { id: number | null };
export interface PayrollRun { month: string; voucher_id: number; gross: number; deduction: number }
export interface PayrollLine { employee_id: number; name: string; unpaid_days: number; gross: number; deduction: number }
export interface BomComponent { item_id: number; qty: number }
export interface Bom { finished_item_id: number; output_qty: number; components: BomComponent[] }
export interface VoucherDoc {
  title: string; company_name: string; company_address: string; company_gstin: string; settings: PrintSettings;
  number: string; date: string; reference: string; narration: string; cancelled: boolean;
  lines: { ledger: string; debit: number; credit: number }[]; total: number; words: string;
}
