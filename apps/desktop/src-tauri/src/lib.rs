//! Tauri command layer. No business rules here: every command delegates to
//! techomato-store / techomato-engine so a different shell can reuse them.
use serde::Serialize;
use std::path::{Path, PathBuf};
use tauri::{Manager, State};
use techomato_migration::{detect, model::SourceData, tally_xml};
use techomato_store::{self as store, Company, CompanyInfo, CompanySummary};
use tokio::sync::{MappedMutexGuard, Mutex, MutexGuard};

struct App {
    data_dir: PathBuf,
    company: Mutex<Option<Company>>,
    /// Parsed migration source awaiting confirmation (dry-run shown to the user).
    staged_import: Mutex<Option<SourceData>>,
}

/// Command error: a plain message for the UI.
#[derive(Debug, Serialize)]
struct E(String);
impl From<store::Error> for E {
    fn from(e: store::Error) -> Self {
        E(e.to_string())
    }
}
impl From<String> for E {
    fn from(e: String) -> Self {
        E(e)
    }
}
impl From<std::io::Error> for E {
    fn from(e: std::io::Error) -> Self {
        E(e.to_string())
    }
}
type R<T> = Result<T, E>;

impl App {
    fn companies_dir(&self) -> PathBuf {
        self.data_dir.join("Companies")
    }
    fn backups_dir(&self) -> PathBuf {
        self.data_dir.join("Backups")
    }
    async fn cur(&self) -> R<MappedMutexGuard<'_, Company>> {
        MutexGuard::try_map(self.company.lock().await, |c| c.as_mut())
            .map_err(|_| E("No company is open. Press F3 to select one.".into()))
    }
}

#[derive(Serialize)]
struct AppInfo {
    version: &'static str,
    data_dir: String,
    companies_dir: String,
}

#[tauri::command]
fn app_info(s: State<'_, App>) -> AppInfo {
    AppInfo {
        version: env!("CARGO_PKG_VERSION"),
        data_dir: s.data_dir.display().to_string(),
        companies_dir: s.companies_dir().display().to_string(),
    }
}

#[derive(Serialize)]
struct CompanyList {
    companies: Vec<CompanySummary>,
    unreadable: Vec<String>,
    open: Option<String>,
}

#[tauri::command]
async fn list_companies(s: State<'_, App>) -> R<CompanyList> {
    let (companies, unreadable) = store::list_companies(&s.companies_dir()).await?;
    let open = s
        .company
        .lock()
        .await
        .as_ref()
        .map(|c| c.path.display().to_string());
    Ok(CompanyList {
        companies,
        unreadable,
        open,
    })
}

async fn replace_open(s: &App, c: Company) {
    if let Some(old) = s.company.lock().await.replace(c) {
        old.close().await;
    }
}

#[tauri::command]
async fn create_company(s: State<'_, App>, info: CompanyInfo) -> R<CompanyInfo> {
    std::fs::create_dir_all(s.companies_dir())?;
    let path = store::new_company_path(&s.companies_dir(), &info.name);
    let c = Company::create(&path, info).await?;
    let info = c.info().await?;
    replace_open(&s, c).await;
    Ok(info)
}

#[tauri::command]
async fn open_company(s: State<'_, App>, path: String) -> R<Opened> {
    let c = Company::open(Path::new(&path)).await?;
    let info = c.info().await?;
    let needs_login = c.security_enabled();
    replace_open(&s, c).await;
    Ok(Opened { info, needs_login })
}

#[derive(Serialize)]
struct Opened {
    info: CompanyInfo,
    needs_login: bool,
}

// ---- Security ----------------------------------------------------------------

#[derive(Serialize)]
struct Session {
    security: bool,
    user: Option<store::User>,
    permissions: Vec<store::Perm>,
}

fn session_of(c: &Company) -> Session {
    Session {
        security: c.security_enabled(),
        user: c.current_user().cloned(),
        permissions: c.permissions(),
    }
}

#[tauri::command]
async fn session(s: State<'_, App>) -> R<Session> {
    Ok(session_of(&*s.cur().await?))
}

#[tauri::command]
async fn login(s: State<'_, App>, username: String, password: String) -> R<Session> {
    let mut c = s.cur().await?;
    c.login(&username, &password).await?;
    Ok(session_of(&c))
}

#[tauri::command]
async fn logout(s: State<'_, App>) -> R<Session> {
    let mut c = s.cur().await?;
    c.logout();
    Ok(session_of(&c))
}

#[tauri::command]
async fn users(s: State<'_, App>) -> R<Vec<store::User>> {
    Ok(s.cur().await?.users().await?)
}

#[tauri::command]
async fn save_user(s: State<'_, App>, input: store::UserInput) -> R<Session> {
    let mut c = s.cur().await?;
    c.save_user(input).await?;
    Ok(session_of(&c))
}

#[tauri::command]
async fn change_password(s: State<'_, App>, old: String, new: String) -> R<()> {
    Ok(s.cur().await?.change_password(&old, &new).await?)
}

#[tauri::command]
async fn login_history(s: State<'_, App>) -> R<Vec<(String, String, bool)>> {
    Ok(s.cur().await?.login_history(200).await?)
}

// ---- Inventory -----------------------------------------------------------------

#[tauri::command]
async fn units(s: State<'_, App>) -> R<Vec<store::Unit>> {
    Ok(s.cur().await?.units().await?)
}

#[tauri::command]
async fn save_unit(
    s: State<'_, App>,
    id: Option<i64>,
    symbol: String,
    name: String,
    decimals: i64,
    uqc: String,
) -> R<i64> {
    Ok(s.cur()
        .await?
        .save_unit(id, &symbol, &name, decimals, &uqc)
        .await?)
}

#[tauri::command]
async fn stock_groups(s: State<'_, App>) -> R<Vec<store::NamedNode>> {
    Ok(s.cur().await?.stock_groups().await?)
}

#[tauri::command]
async fn save_stock_group(
    s: State<'_, App>,
    id: Option<i64>,
    name: String,
    parent_id: Option<i64>,
) -> R<i64> {
    Ok(s.cur()
        .await?
        .save_stock_group(id, &name, parent_id)
        .await?)
}

#[tauri::command]
async fn godowns(s: State<'_, App>) -> R<Vec<store::NamedNode>> {
    Ok(s.cur().await?.godowns().await?)
}

#[tauri::command]
async fn save_godown(
    s: State<'_, App>,
    id: Option<i64>,
    name: String,
    parent_id: Option<i64>,
) -> R<i64> {
    Ok(s.cur().await?.save_godown(id, &name, parent_id).await?)
}

#[tauri::command]
async fn stock_items(s: State<'_, App>) -> R<Vec<store::StockItem>> {
    Ok(s.cur().await?.stock_items().await?)
}

#[tauri::command]
async fn save_stock_item(s: State<'_, App>, input: store::StockItemInput) -> R<i64> {
    Ok(s.cur().await?.save_stock_item(input).await?)
}

#[tauri::command]
async fn delete_stock_item(s: State<'_, App>, id: i64) -> R<()> {
    Ok(s.cur().await?.delete_stock_item(id).await?)
}

#[tauri::command]
async fn stock_summary(
    s: State<'_, App>,
    from: String,
    to: String,
) -> R<Vec<store::StockSummaryRow>> {
    Ok(s.cur().await?.stock_summary(&from, &to).await?)
}

#[tauri::command]
async fn item_vouchers(
    s: State<'_, App>,
    item_id: i64,
    from: String,
    to: String,
) -> R<Vec<store::ItemVoucherRow>> {
    Ok(s.cur().await?.item_vouchers(item_id, &from, &to).await?)
}

#[tauri::command]
async fn godown_summary(s: State<'_, App>, as_of: String) -> R<Vec<store::GodownStock>> {
    Ok(s.cur().await?.godown_summary(&as_of).await?)
}

// ---- Year-end ----------------------------------------------------------------------

#[tauri::command]
async fn financial_years(s: State<'_, App>) -> R<Vec<store::FinancialYear>> {
    Ok(s.cur().await?.financial_years().await?)
}

#[tauri::command]
async fn close_checklist(s: State<'_, App>, fy_end: String) -> R<Vec<String>> {
    Ok(s.cur().await?.close_checklist(&fy_end).await?)
}

#[tauri::command]
async fn close_year(s: State<'_, App>, fy_end: String) -> R<()> {
    Ok(s.cur().await?.close_year(&fy_end).await?)
}

#[tauri::command]
async fn reopen_year(s: State<'_, App>, fy_end: String) -> R<()> {
    Ok(s.cur().await?.reopen_year(&fy_end).await?)
}

// ---- Manufacturing -----------------------------------------------------------------

#[tauri::command]
async fn boms(s: State<'_, App>) -> R<Vec<store::Bom>> {
    Ok(s.cur().await?.boms().await?)
}

#[tauri::command]
async fn save_bom(
    s: State<'_, App>,
    finished: i64,
    output_qty: i64,
    components: Vec<store::BomComponent>,
) -> R<()> {
    Ok(s.cur()
        .await?
        .save_bom(finished, output_qty, &components)
        .await?)
}

#[tauri::command]
async fn delete_bom(s: State<'_, App>, finished: i64) -> R<()> {
    Ok(s.cur().await?.delete_bom(finished).await?)
}

#[tauri::command]
async fn produce(s: State<'_, App>, finished: i64, qty: i64, date: String, godown: i64) -> R<i64> {
    Ok(s.cur().await?.produce(finished, qty, &date, godown).await?)
}

// ---- Payroll -----------------------------------------------------------------------

#[tauri::command]
async fn employees(s: State<'_, App>) -> R<Vec<store::Employee>> {
    Ok(s.cur().await?.employees().await?)
}

#[tauri::command]
async fn save_employee(s: State<'_, App>, employee: store::EmployeeInput) -> R<i64> {
    Ok(s.cur().await?.save_employee(employee).await?)
}

#[tauri::command]
async fn payroll_runs(s: State<'_, App>) -> R<Vec<store::PayrollRun>> {
    Ok(s.cur().await?.payroll_runs().await?)
}

#[tauri::command]
async fn payroll_lines(s: State<'_, App>, month: String) -> R<Vec<store::PayrollLine>> {
    Ok(s.cur().await?.payroll_lines(&month).await?)
}

#[tauri::command]
async fn run_payroll(
    s: State<'_, App>,
    month: String,
    expense: i64,
    payable: i64,
    deductions: i64,
    unpaid: Vec<(i64, i64)>,
) -> R<i64> {
    Ok(s.cur()
        .await?
        .run_payroll(&month, expense, payable, deductions, &unpaid)
        .await?)
}

// ---- Budgets -----------------------------------------------------------------------

#[tauri::command]
async fn save_budget(s: State<'_, App>, ledger_id: i64, date: String, amount: i64) -> R<()> {
    Ok(s.cur().await?.save_budget(ledger_id, &date, amount).await?)
}

#[tauri::command]
async fn budget_report(s: State<'_, App>, date: String) -> R<Vec<store::BudgetRow>> {
    Ok(s.cur().await?.budget_report(&date).await?)
}

// ---- Cost centres and currencies ---------------------------------------------------

#[tauri::command]
async fn cost_centres(s: State<'_, App>) -> R<Vec<store::CostCentre>> {
    Ok(s.cur().await?.cost_centres().await?)
}

#[tauri::command]
async fn save_cost_centre(
    s: State<'_, App>,
    id: Option<i64>,
    name: String,
    parent_id: Option<i64>,
) -> R<i64> {
    Ok(s.cur()
        .await?
        .save_cost_centre(id, &name, parent_id)
        .await?)
}

#[tauri::command]
async fn delete_cost_centre(s: State<'_, App>, id: i64) -> R<()> {
    Ok(s.cur().await?.delete_cost_centre(id).await?)
}

#[tauri::command]
async fn cost_centre_summary(
    s: State<'_, App>,
    from: String,
    to: String,
) -> R<Vec<store::CostRow>> {
    Ok(s.cur().await?.cost_centre_summary(&from, &to).await?)
}

#[tauri::command]
async fn cost_centre_breakup(
    s: State<'_, App>,
    id: i64,
    from: String,
    to: String,
) -> R<Vec<(String, i64, i64)>> {
    Ok(s.cur().await?.cost_centre_breakup(id, &from, &to).await?)
}

#[tauri::command]
async fn currencies(s: State<'_, App>) -> R<Vec<store::Currency>> {
    Ok(s.cur().await?.currencies().await?)
}

#[tauri::command]
async fn save_currency(s: State<'_, App>, input: store::Currency) -> R<i64> {
    Ok(s.cur().await?.save_currency(input).await?)
}

#[tauri::command]
async fn exchange_rates(s: State<'_, App>, currency_id: i64) -> R<Vec<store::ExchangeRate>> {
    Ok(s.cur().await?.exchange_rates(currency_id).await?)
}

#[tauri::command]
async fn save_exchange_rate(s: State<'_, App>, input: store::ExchangeRate) -> R<()> {
    Ok(s.cur().await?.save_exchange_rate(input).await?)
}

#[tauri::command]
async fn rate_on(s: State<'_, App>, currency_id: i64, date: String) -> R<Option<i64>> {
    Ok(s.cur().await?.rate_on(currency_id, &date).await?)
}

#[tauri::command]
async fn forex_position(s: State<'_, App>, as_of: String) -> R<Vec<store::ForexRow>> {
    Ok(s.cur().await?.forex_position(&as_of).await?)
}

// ---- Printing --------------------------------------------------------------------

/// Save the page as shown for printing (the print stylesheet applies) to a PDF file, without a print dialog.
/// Windows only: uses the WebView2 PrintToPdf call.
#[tauri::command]
async fn export_pdf(window: tauri::WebviewWindow, path: String) -> Result<(), String> {
    #[cfg(windows)]
    {
        use webview2_com::{
            Microsoft::Web::WebView2::Win32::ICoreWebView2_7, PrintToPdfCompletedHandler,
        };
        use windows::core::{Interface, HSTRING};
        let (tx, rx) = tokio::sync::oneshot::channel::<Result<(), String>>();
        let tx = std::sync::Arc::new(std::sync::Mutex::new(Some(tx)));
        type Done = std::sync::Arc<
            std::sync::Mutex<Option<tokio::sync::oneshot::Sender<Result<(), String>>>>,
        >;
        let report = |tx: &Done, r: Result<(), String>| {
            if let Some(t) = tx.lock().unwrap().take() {
                let _ = t.send(r);
            }
        };
        let tx_in = tx.clone();
        window
            .with_webview(move |wv| unsafe {
                let core7: ICoreWebView2_7 =
                    match wv.controller().CoreWebView2().and_then(|c| c.cast()) {
                        Ok(c) => c,
                        Err(e) => return report(&tx_in, Err(e.to_string())),
                    };
                let tx_done = tx_in.clone();
                let handler = PrintToPdfCompletedHandler::create(Box::new(move |res, ok| {
                    let r = match res {
                        Ok(()) if ok => Ok(()),
                        Ok(()) => Err("The PDF could not be written".to_string()),
                        Err(e) => Err(e.to_string()),
                    };
                    report(&tx_done, r);
                    Ok(())
                }));
                if let Err(e) = core7.PrintToPdf(&HSTRING::from(path.as_str()), None, &handler) {
                    report(&tx_in, Err(e.to_string()));
                }
            })
            .map_err(|e| e.to_string())?;
        rx.await
            .map_err(|_| "PDF export did not finish".to_string())?
    }
    #[cfg(not(windows))]
    {
        let _ = (window, path);
        Err(
            "Direct PDF export is only available on Windows; use Print and choose Save as PDF"
                .into(),
        )
    }
}

#[tauri::command]
fn amount_words(paise: i64) -> String {
    techomato_engine::words::amount_in_words(paise)
}

#[tauri::command]
async fn voucher_document(s: State<'_, App>, voucher_id: i64) -> R<store::VoucherDoc> {
    Ok(s.cur().await?.voucher_document(voucher_id).await?)
}

#[tauri::command]
async fn invoice_document(s: State<'_, App>, voucher_id: i64) -> R<store::InvoiceDoc> {
    Ok(s.cur().await?.invoice_document(voucher_id).await?)
}

#[tauri::command]
async fn print_settings(s: State<'_, App>) -> R<store::PrintSettings> {
    Ok(s.cur().await?.print_settings().await?)
}

#[tauri::command]
async fn save_print_settings(s: State<'_, App>, input: store::PrintSettings) -> R<()> {
    Ok(s.cur().await?.save_print_settings(input).await?)
}

// ---- Banking ---------------------------------------------------------------------

#[tauri::command]
async fn bank_ledgers(s: State<'_, App>) -> R<Vec<(i64, String)>> {
    Ok(s.cur().await?.bank_ledgers().await?)
}

#[tauri::command]
async fn bank_book(
    s: State<'_, App>,
    ledger_id: i64,
    from: String,
    to: String,
) -> R<store::BankBook> {
    Ok(s.cur().await?.bank_book(ledger_id, &from, &to).await?)
}

#[tauri::command]
async fn set_bank_date(
    s: State<'_, App>,
    voucher_id: i64,
    ledger_id: i64,
    bank_date: Option<String>,
) -> R<()> {
    Ok(s.cur()
        .await?
        .set_bank_date(voucher_id, ledger_id, bank_date)
        .await?)
}

/// Reads a bank statement CSV (read-only) and proposes matches; nothing is written.
#[tauri::command]
async fn match_statement(
    s: State<'_, App>,
    ledger_id: i64,
    path: String,
    days: i64,
) -> R<Vec<store::StatementMatch>> {
    let text = std::fs::read_to_string(&path).map_err(|e| format!("Cannot read {path}: {e}"))?;
    let lines = store::parse_statement(&text)?;
    Ok(s.cur()
        .await?
        .match_statement(ledger_id, lines, days)
        .await?)
}

#[tauri::command]
async fn group_voucher_ids(s: State<'_, App>, group_id: i64, from: String, to: String) -> R<Vec<i64>> {
    Ok(s.cur().await?.group_voucher_ids(group_id, &from, &to).await?)
}

#[tauri::command]
async fn bank_instruments(s: State<'_, App>, kind: String, from: String, to: String) -> R<Vec<store::BankInstrument>> {
    Ok(s.cur().await?.bank_instruments(&kind, &from, &to).await?)
}

#[tauri::command]
async fn cheques(s: State<'_, App>, ledger_id: i64) -> R<Vec<store::Cheque>> {
    Ok(s.cur().await?.cheques(ledger_id).await?)
}

#[tauri::command]
async fn save_cheque(s: State<'_, App>, input: store::Cheque) -> R<i64> {
    Ok(s.cur().await?.save_cheque(input).await?)
}

#[tauri::command]
async fn lock_date(s: State<'_, App>) -> R<Option<String>> {
    Ok(s.cur().await?.lock_date().await?)
}

#[tauri::command]
async fn set_lock_date(s: State<'_, App>, date: Option<String>) -> R<()> {
    Ok(s.cur().await?.set_lock_date(date).await?)
}

// ---- GST -----------------------------------------------------------------------

#[tauri::command]
async fn gst_rates(s: State<'_, App>) -> R<Vec<store::GstRate>> {
    Ok(s.cur().await?.gst_rates().await?)
}

#[tauri::command]
async fn save_gst_rate(s: State<'_, App>, input: store::GstRate) -> R<i64> {
    Ok(s.cur().await?.save_gst_rate(input).await?)
}

#[tauri::command]
async fn delete_gst_rate(s: State<'_, App>, id: i64) -> R<()> {
    Ok(s.cur().await?.delete_gst_rate(id).await?)
}

#[tauri::command]
async fn gst_rate_for_item(s: State<'_, App>, item_id: i64, date: String) -> R<(u32, u32)> {
    Ok(s.cur().await?.rate_for_item(item_id, &date).await?)
}

#[derive(Serialize)]
struct Gstr1Json {
    json: String,
    warnings: Vec<String>,
}

#[tauri::command]
async fn gstr1_json(s: State<'_, App>, from: String, to: String) -> R<Gstr1Json> {
    let (doc, warnings) = s.cur().await?.gstr1_json(&from, &to).await?;
    Ok(Gstr1Json {
        json: serde_json::to_string_pretty(&doc).map_err(|e| E(e.to_string()))?,
        warnings,
    })
}

// ---- Bill-wise -----------------------------------------------------------------

#[tauri::command]
async fn pending_bills(
    s: State<'_, App>,
    ledger_id: i64,
    as_of: String,
    exclude_voucher: Option<i64>,
) -> R<Vec<techomato_engine::bills::OpenBill>> {
    Ok(s.cur()
        .await?
        .pending_bills(ledger_id, &as_of, exclude_voucher)
        .await?)
}

#[tauri::command]
async fn suggest_bills(
    s: State<'_, App>,
    ledger_id: i64,
    amount: i64,
    as_of: String,
    exclude_voucher: Option<i64>,
) -> R<Vec<techomato_engine::bills::Allocation>> {
    Ok(s.cur()
        .await?
        .suggest_bills(ledger_id, amount, &as_of, exclude_voucher)
        .await?)
}

#[tauri::command]
async fn outstanding(
    s: State<'_, App>,
    receivables: bool,
    as_of: String,
) -> R<Vec<store::OutstandingRow>> {
    Ok(s.cur().await?.outstanding(receivables, &as_of).await?)
}

#[tauri::command]
async fn close_company(s: State<'_, App>) -> R<()> {
    if let Some(c) = s.company.lock().await.take() {
        c.close().await;
    }
    Ok(())
}

#[tauri::command]
async fn company_info(s: State<'_, App>) -> R<CompanyInfo> {
    Ok(s.cur().await?.info().await?)
}

#[tauri::command]
async fn update_company(s: State<'_, App>, info: CompanyInfo) -> R<()> {
    Ok(s.cur().await?.update_info(info).await?)
}

#[tauri::command]
fn gst_states() -> Vec<(&'static str, &'static str)> {
    techomato_engine::gst::STATES.to_vec()
}

#[tauri::command]
async fn groups(s: State<'_, App>) -> R<Vec<store::Group>> {
    Ok(s.cur().await?.groups().await?)
}

#[tauri::command]
async fn save_group(s: State<'_, App>, id: Option<i64>, name: String, parent_id: i64) -> R<i64> {
    Ok(s.cur().await?.save_group(id, &name, parent_id).await?)
}

#[tauri::command]
async fn delete_group(s: State<'_, App>, id: i64) -> R<()> {
    Ok(s.cur().await?.delete_group(id).await?)
}

#[tauri::command]
async fn ledgers(s: State<'_, App>) -> R<Vec<store::Ledger>> {
    Ok(s.cur().await?.ledgers().await?)
}

#[tauri::command]
async fn save_ledger(s: State<'_, App>, input: store::LedgerInput) -> R<i64> {
    Ok(s.cur().await?.save_ledger(input).await?)
}

#[tauri::command]
async fn delete_ledger(s: State<'_, App>, id: i64) -> R<()> {
    Ok(s.cur().await?.delete_ledger(id).await?)
}

#[tauri::command]
async fn voucher_types(s: State<'_, App>) -> R<Vec<store::VoucherType>> {
    Ok(s.cur().await?.voucher_types().await?)
}

#[tauri::command]
async fn save_voucher_type(s: State<'_, App>, id: Option<i64>, name: String, base_type: String, prefix: String, suffix: String, next_number: i64) -> R<i64> {
    Ok(s.cur().await?.save_voucher_type(id, &name, &base_type, &prefix, &suffix, next_number).await?)
}

#[tauri::command]
async fn save_voucher(s: State<'_, App>, input: store::VoucherInput) -> R<i64> {
    Ok(s.cur().await?.save_voucher(input).await?)
}

#[tauri::command]
async fn voucher(s: State<'_, App>, id: i64) -> R<store::VoucherDetail> {
    Ok(s.cur().await?.voucher(id).await?)
}

#[tauri::command]
async fn cancel_voucher(s: State<'_, App>, id: i64, reason: String) -> R<()> {
    Ok(s.cur().await?.cancel_voucher(id, &reason).await?)
}

#[tauri::command]
async fn day_book(
    s: State<'_, App>,
    from: String,
    to: String,
    voucher_type: Option<i64>,
) -> R<Vec<store::DayBookRow>> {
    Ok(s.cur().await?.day_book(&from, &to, voucher_type).await?)
}

#[tauri::command]
async fn trial_balance(
    s: State<'_, App>,
    from: String,
    to: String,
    group: Option<i64>,
) -> R<Vec<techomato_engine::statements::Row>> {
    Ok(s.cur().await?.trial_balance(&from, &to, group).await?)
}

#[tauri::command]
async fn profit_and_loss(
    s: State<'_, App>,
    from: String,
    to: String,
) -> R<techomato_engine::statements::ProfitAndLoss> {
    Ok(s.cur().await?.profit_and_loss(&from, &to).await?)
}

#[tauri::command]
async fn balance_sheet(
    s: State<'_, App>,
    from: String,
    to: String,
) -> R<techomato_engine::statements::BalanceSheet> {
    Ok(s.cur().await?.balance_sheet(&from, &to).await?)
}

#[tauri::command]
async fn ledger_report(
    s: State<'_, App>,
    ledger_id: i64,
    from: String,
    to: String,
) -> R<store::LedgerReport> {
    Ok(s.cur().await?.ledger_report(ledger_id, &from, &to).await?)
}

#[tauri::command]
async fn gstr1(s: State<'_, App>, from: String, to: String) -> R<store::Gstr1> {
    Ok(s.cur().await?.gstr1(&from, &to).await?)
}

#[tauri::command]
async fn gstr3b(s: State<'_, App>, from: String, to: String) -> R<store::Gstr3b> {
    Ok(s.cur().await?.gstr3b(&from, &to).await?)
}

#[tauri::command]
async fn audit_log(s: State<'_, App>) -> R<Vec<store::AuditEntry>> {
    Ok(s.cur().await?.audit_log(500).await?)
}

#[tauri::command]
async fn backup_company(s: State<'_, App>) -> R<CompanySummary> {
    let c = s.cur().await?;
    let stem = c
        .path
        .file_stem()
        .and_then(|x| x.to_str())
        .unwrap_or("company")
        .to_string();
    let ts = chrono::Local::now().format("%Y%m%d-%H%M%S");
    Ok(
        c.backup(&s.backups_dir().join(format!("{stem}-{ts}.tacc.bak")))
            .await?,
    )
}

#[tauri::command]
async fn backup_history(s: State<'_, App>) -> R<Vec<(String, String, bool)>> {
    Ok(s.cur().await?.backup_history().await?)
}

#[tauri::command]
async fn inspect_backup(path: String) -> R<CompanySummary> {
    Ok(store::inspect_backup(Path::new(&path)).await?)
}

/// Restore over the open company: close it, restore (keeping the old file), reopen.
#[tauri::command]
async fn restore_backup(s: State<'_, App>, path: String) -> R<Restored> {
    let mut guard = s.company.lock().await;
    guard
        .as_ref()
        .ok_or_else(|| E("Open the company to restore into first".into()))?
        .require(store::Perm::Restore)?;
    let c = guard.take().expect("checked above");
    let target = c.path.clone();
    c.close().await;
    let result = store::restore(Path::new(&path), &target).await;
    let reopened = Company::open(&target).await?;
    let needs_login = reopened.security_enabled();
    *guard = Some(reopened);
    Ok(Restored {
        kept: result?,
        needs_login,
    })
}

#[derive(Serialize)]
struct Restored {
    kept: Option<String>,
    needs_login: bool,
}

#[tauri::command]
fn backups_dir(s: State<'_, App>) -> String {
    s.backups_dir().display().to_string()
}

#[tauri::command]
fn write_text_file(path: String, content: String) -> R<()> {
    Ok(std::fs::write(path, content)?)
}

/// Reads a PNG/JPEG (read-only) and returns it as a data: URI for the invoice logo.
#[tauri::command]
fn read_logo(path: String) -> R<String> {
    use base64::Engine;
    let bytes = std::fs::read(&path).map_err(|e| format!("Cannot read {path}: {e}"))?;
    let mime = if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        "image/png"
    } else if bytes.starts_with(&[0xFF, 0xD8]) {
        "image/jpeg"
    } else {
        return Err("The logo must be a PNG or JPEG image".to_string().into());
    };
    Ok(format!(
        "data:{mime};base64,{}",
        base64::engine::general_purpose::STANDARD.encode(bytes)
    ))
}

// ---- Tally migration -------------------------------------------------------

#[tauri::command]
async fn detect_tally() -> Vec<detect::Installation> {
    tokio::task::spawn_blocking(detect::detect)
        .await
        .unwrap_or_default()
}

#[tauri::command]
fn inspect_tally_folder(path: String) -> TallyFolder {
    let p = Path::new(&path);
    TallyFolder {
        installation: detect::inspect(p),
        companies: detect::companies_in(p),
        exports: xml_files(p),
    }
}

#[derive(Serialize)]
struct TallyFolder {
    installation: Option<detect::Installation>,
    companies: Vec<String>,
    exports: Vec<String>,
}

fn xml_files(dir: &Path) -> Vec<String> {
    std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.extension()
                .map(|x| x.eq_ignore_ascii_case("xml"))
                .unwrap_or(false)
        })
        .map(|p| p.display().to_string())
        .collect()
}

/// Parse export files (read-only) and return a dry-run plan against the open company.
#[tauri::command]
async fn stage_tally_import(s: State<'_, App>, paths: Vec<String>) -> R<store::ImportPlan> {
    let mut files: Vec<String> = Vec::new();
    for p in &paths {
        if Path::new(p).is_dir() {
            files.extend(xml_files(Path::new(p)))
        } else {
            files.push(p.clone())
        }
    }
    if files.is_empty() {
        return Err(E("No XML export files found in the selection".into()));
    }
    let mut merged = SourceData::default();
    for f in &files {
        let bytes = std::fs::read(f)?;
        merged.merge(
            tally_xml::parse(&tally_xml::decode(&bytes), f).map_err(|e| E(format!("{f}: {e}")))?,
        );
    }
    let plan = s.cur().await?.plan_import(&merged).await?;
    *s.staged_import.lock().await = Some(merged);
    Ok(plan)
}

#[tauri::command]
async fn commit_tally_import(s: State<'_, App>) -> R<store::ImportReport> {
    let src = s
        .staged_import
        .lock()
        .await
        .take()
        .ok_or_else(|| E("Nothing staged for import".into()))?;
    let c = s.cur().await?;
    // Safety net: snapshot the company before writing imported data.
    let ts = chrono::Local::now().format("%Y%m%d-%H%M%S");
    c.backup(&s.backups_dir().join(format!("pre-import-{ts}.tacc.bak")))
        .await?;
    Ok(c.import(&src).await?)
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            // Override for portable use and for automated tests (keeps real company data untouched).
            let data_dir = match std::env::var_os("TECHOMATO_DATA_DIR") {
                Some(d) => std::path::PathBuf::from(d),
                None => app.path().app_data_dir()?,
            };
            std::fs::create_dir_all(data_dir.join("Companies"))?;
            app.manage(App {
                data_dir,
                company: Mutex::new(None),
                staged_import: Mutex::new(None),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            app_info,
            list_companies,
            create_company,
            open_company,
            close_company,
            company_info,
            update_company,
            gst_states,
            groups,
            save_group,
            delete_group,
            ledgers,
            save_ledger,
            delete_ledger,
            voucher_types,
            save_voucher_type,
            save_voucher,
            voucher,
            cancel_voucher,
            day_book,
            trial_balance,
            profit_and_loss,
            balance_sheet,
            ledger_report,
            gstr1,
            gstr3b,
            audit_log,
            backup_company,
            backup_history,
            inspect_backup,
            restore_backup,
            backups_dir,
            write_text_file,
            read_logo,
            detect_tally,
            inspect_tally_folder,
            stage_tally_import,
            commit_tally_import,
            session,
            login,
            logout,
            users,
            save_user,
            change_password,
            login_history,
            pending_bills,
            suggest_bills,
            outstanding,
            units,
            save_unit,
            stock_groups,
            save_stock_group,
            godowns,
            save_godown,
            stock_items,
            save_stock_item,
            delete_stock_item,
            stock_summary,
            item_vouchers,
            godown_summary,
            boms,
            save_bom,
            delete_bom,
            produce,
            employees,
            save_employee,
            payroll_runs,
            payroll_lines,
            run_payroll,
            save_budget,
            budget_report,
            financial_years,
            close_checklist,
            close_year,
            reopen_year,
            cost_centres,
            save_cost_centre,
            delete_cost_centre,
            cost_centre_summary,
            cost_centre_breakup,
            currencies,
            save_currency,
            exchange_rates,
            save_exchange_rate,
            rate_on,
            forex_position,
            invoice_document,
            voucher_document,
            amount_words,
            export_pdf,
            print_settings,
            save_print_settings,
            bank_ledgers,
            bank_book,
            set_bank_date,
            match_statement,
            group_voucher_ids,
            bank_instruments,
            cheques,
            save_cheque,
            lock_date,
            set_lock_date,
            gst_rates,
            save_gst_rate,
            delete_gst_rate,
            gst_rate_for_item,
            gstr1_json
        ])
        .run(tauri::generate_context!())
        .expect("error while running Techomato Accounts");
}
