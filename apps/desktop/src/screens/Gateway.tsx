// Gateway: the home menu. Every module is one keystroke away.
import { useApp } from "../context";
import { Menu, MenuItem } from "../components/Menu";
import { Dashboard } from "./Dashboard";
import { RatioAnalysis } from "./RatioAnalysis";
import { MoreReports } from "./MoreReports";
import { SubMenu } from "../components/SubMenu";
import { showDate } from "../format";
import { MastersMenu } from "./Masters";
import { ChartOfAccounts } from "./ChartOfAccounts";
import { VoucherEntry } from "./VoucherEntry";
import { DayBook } from "./DayBook";
import { ProfitLoss } from "./ProfitLoss";
import { BalanceSheet } from "./BalanceSheet";
import { TallyImport } from "./TallyImport";
import { DataManagement } from "./DataManagement";
import { AuditLog } from "./AuditLog";
import { Startup } from "./Startup";
import { api } from "../api";
import { SecurityMenu } from "./Users";
import { StockSummary } from "./InventoryReports";
import { Login } from "./Login";
import { BankingMenu } from "./Banking";
import { YearEnd } from "./YearEnd";
import { PrintSettingsForm } from "./InvoicePrint";

export function Gateway() {
  const app = useApp();
  const c = app.company!;
  const firstType = app.vtypes.find((t) => t.name === "Payment") ?? app.vtypes[0];
  const items: MenuItem[] = [
    { label: "Masters", heading: true },
    { label: "Create", hotkey: "C", disabled: !app.can("Masters"), onSelect: () => app.push(<MastersMenu mode="create" />, "Master Creation") },
    { label: "Alter", hotkey: "A", disabled: !app.can("Masters"), onSelect: () => app.push(<MastersMenu mode="alter" />, "Master Alteration") },
    { label: "Chart of Accounts", hotkey: "H", onSelect: () => app.push(<ChartOfAccounts />, "Chart of Accounts") },
    { label: "Transactions", heading: true },
    { label: "Vouchers", hotkey: "V", disabled: !app.can("VoucherCreate"), onSelect: () => firstType && app.push(<VoucherEntry typeId={firstType.id} />, "Voucher Creation") },
    { label: "Day Book", hotkey: "K", disabled: !app.can("Reports") && !app.can("VoucherCreate"), onSelect: () => app.push(<DayBook />, "Day Book") },
    { label: "Utilities", heading: true },
    { label: "Banking", hotkey: "N", disabled: !app.can("Reports"), onSelect: () => app.push(<BankingMenu />, "Banking") },
    { label: "Reports", heading: true },
    { label: "Balance Sheet", hotkey: "B", disabled: !app.can("Reports"), onSelect: () => app.push(<BalanceSheet />, "Balance Sheet") },
    { label: "Profit & Loss A/c", hotkey: "P", disabled: !app.can("Reports"), onSelect: () => app.push(<ProfitLoss />, "Profit & Loss A/c") },
    { label: "Stock Summary", hotkey: "S", disabled: !app.can("Reports"), onSelect: () => app.push(<StockSummary />, "Stock Summary") },
    { label: "Ratio Analysis", hotkey: "R", disabled: !app.can("Reports"), onSelect: () => app.push(<RatioAnalysis />, "Ratio Analysis") },
    { label: "", gap: true },
    { label: "Display More Reports", hotkey: "D", disabled: !app.can("Reports"), onSelect: () => app.push(<MoreReports />, "Display More Reports") },
    { label: "Dashboard", hotkey: "O", disabled: !app.can("Reports"), onSelect: () => app.push(<Dashboard />, "Dashboard") },
    { label: "More Utilities", hotkey: "U", onSelect: () => app.push(<MoreUtilities />, "Utilities") },
    { label: "", gap: true },
    ...(app.session?.user ? [{ label: "Log out / switch user", hotkey: "W", onSelect: async () => {
      app.setSession(await api.logout());
      app.reset(<Login />, "Login");
    } }] : []),
    { label: "Quit", hotkey: "Q", onSelect: async () => {
      if (!(await app.confirm(`Close ${c.name}?`))) return;
      await api.closeCompany();
      app.setCompany(null);
      app.reset(<Startup />, "Select Company");
    } },
  ];
  return (
    <div className="split">
      <div className="panel info gw-left">
        <div className="gw-row">
          <div><div className="gw-cap">Current Period</div><div className="gw-val">{showDate(app.period.from)} to {showDate(app.period.to)}</div></div>
          <div className="gw-right"><div className="gw-cap">Current Date</div><div className="gw-val">{showDate(app.vDate)}</div></div>
        </div>
        <div className="gw-row gw-co">
          <div><div className="gw-cap">Name of Company</div><div className="gw-val">{c.name}</div></div>
          <div className="gw-right"><div className="gw-cap">Books from</div><div className="gw-val">{showDate(c.books_from)}</div></div>
        </div>
        <div className="gw-note">{c.gstin ? `GSTIN ${c.gstin} · ` : ""}{app.ledgers.length} ledgers</div>
      </div>
      <div className="gw-menu"><Menu title="Gateway of Techomato" items={items} /></div>
    </div>
  );
}

/** Tally's "Display More Reports": every report beyond the Gateway's four. */
/** Company housekeeping that Tally keeps on its top bar (Data, Import, Export) and under F-keys. */
function MoreUtilities() {
  const app = useApp();
  return (
    <SubMenu title="Utilities" items={[
      { label: "Data", heading: true },
      { label: "Import from Tally", hotkey: "I", disabled: !app.can("Import"), onSelect: () => app.push(<TallyImport />, "Tally Migration") },
      { label: "Data Management (Backup/Restore)", hotkey: "D", disabled: !app.can("Backup"), onSelect: () => app.push(<DataManagement />, "Data Management") },
      { label: "Year-End Close", hotkey: "F", disabled: !app.can("ManageCompany"), onSelect: () => app.push(<YearEnd />, "Financial Years") },
      { label: "Invoice Print Settings", hotkey: "R", disabled: !app.can("ManageCompany"), onSelect: () => app.push(<PrintSettingsForm />, "Invoice Print Settings") },
      { label: "Security", heading: true },
      { label: "Users & Security", hotkey: "Y", onSelect: () => app.push(<SecurityMenu />, "Users & Security") },
      { label: "Audit Log", hotkey: "U", disabled: !app.can("AuditLog"), onSelect: () => app.push(<AuditLog />, "Audit Log") },
      { label: "", gap: true },
      { label: "Quit", hotkey: "Q", onSelect: () => app.pop() },
    ]} />
  );
}
