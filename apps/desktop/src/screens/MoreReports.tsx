// "Display More Reports" laid out like Tally's: Accounting, Inventory, Statutory and Exception groups,
// with Account Books, Statements of Accounts, Inventory Books and the rest as nested menus.
import { useEffect, useState } from "react";
import { api, errText, DayBookRow, Row, VoucherType } from "../api";
import { useApp, useActive } from "../context";
import { SubMenu } from "../components/SubMenu";
import { Table } from "../components/Table";
import { Picker } from "../components/Picker";
import { Field } from "../components/Form";
import { useReportKeys, ReportHint, csvAmt } from "../components/ReportKeys";
import { drcr, fmt, showDate } from "../format";
import { monthRanges } from "../months";
import { TrialBalance } from "./TrialBalance";
import { DayBook } from "./DayBook";
import { CashFlow } from "./CashFlow";
import { FundsFlow } from "./FundsFlow";
import { LedgerSelect } from "./LedgerReport";
import { Outstanding, OutstandingMenu } from "./Outstanding";
import { InventoryBooks, StatementsOfInventory, AnalysisMenu } from "./MoreStatements";
import { GstMenu } from "./GstReports";
import { ExceptionMenu } from "./Exceptions";
import { CostCentreSummary, ForexPosition } from "./CostCurrency";
import { Budgets } from "./Budgets";
import { Payroll } from "./Payroll";

export function MoreReports() {
  const app = useApp();
  const r = !app.can("Reports");
  return (
    <SubMenu title="Display More Reports" items={[
      { label: "Accounting", heading: true },
      { label: "Trial Balance", hotkey: "T", disabled: r, onSelect: () => app.push(<TrialBalance group={null} title="Trial Balance" />, "Trial Balance") },
      { label: "Day Book", hotkey: "K", disabled: r, onSelect: () => app.push(<DayBook />, "Day Book") },
      { label: "Cash Flow", hotkey: "C", disabled: r, onSelect: () => app.push(<CashFlow />, "Cash Flow") },
      { label: "Funds Flow", hotkey: "F", disabled: r, onSelect: () => app.push(<FundsFlow />, "Funds Flow") },
      { label: "", gap: true },
      { label: "Account Books", hotkey: "A", disabled: r, onSelect: () => app.push(<AccountBooks />, "Account Books") },
      { label: "Statements of Accounts", hotkey: "S", disabled: r, onSelect: () => app.push(<StatementsOfAccounts />, "Statements of Accounts") },
      { label: "Inventory", heading: true },
      { label: "Inventory Books", hotkey: "I", disabled: r, onSelect: () => app.push(<InventoryBooks />, "Inventory Books") },
      { label: "Statements of Inventory", hotkey: "E", disabled: r, onSelect: () => app.push(<StatementsOfInventory />, "Statements of Inventory") },
      { label: "Statutory", heading: true },
      { label: "Statutory Reports", hotkey: "O", disabled: r, onSelect: () => app.push(<StatutoryReports />, "Statutory Reports") },
      { label: "Exception", heading: true },
      { label: "Exception Reports", hotkey: "X", disabled: r, onSelect: () => app.push(<ExceptionMenu />, "Exception Reports") },
      { label: "Analysis & Verification", hotkey: "V", disabled: r, onSelect: () => app.push(<AnalysisMenu />, "Analysis & Verification") },
      { label: "", gap: true },
      { label: "Quit", hotkey: "Q", onSelect: () => app.pop() },
    ]} />
  );
}

function AccountBooks() {
  const app = useApp();
  const reg = (base: string, hotkey: string) => ({ label: `${base} Register`, hotkey, onSelect: () => app.push(<Register base={base} />, `${base} Register`) });
  return (
    <SubMenu title="Account Books" items={[
      { label: "Summary", heading: true },
      { label: "Cash/Bank Book(s)", hotkey: "B", onSelect: () => app.push(<CashBankSummary />, "Cash/Bank Summary") },
      { label: "Ledger", hotkey: "L", onSelect: () => app.push(<LedgerSelect />, "Ledger") },
      { label: "", gap: true },
      { label: "Group Summary", hotkey: "G", onSelect: () => app.push(<GroupSummaryPick />, "Group Summary") },
      { label: "Group Vouchers", hotkey: "V", onSelect: () => app.push(<GroupSummaryPick vouchers />, "Group Vouchers") },
      { label: "Registers", heading: true },
      reg("Contra", "T"), reg("Payment", "Y"), reg("Receipt", "R"), { label: "", gap: true },
      reg("Sales", "S"), reg("Purchase", "P"), { label: "", gap: true },
      reg("Journal", "J"), reg("Debit Note", "D"), reg("Credit Note", "E"),
      { label: "", gap: true },
      { label: "Quit", hotkey: "Q", onSelect: () => app.pop() },
    ]} />
  );
}

/** Our extras (cost centres, currency, budgets, payroll) sit here with Outstandings and Statistics. */
function StatementsOfAccounts() {
  const app = useApp();
  return (
    <SubMenu title="Statements of Accounts" items={[
      { label: "Outstandings", hotkey: "O", onSelect: () => app.push(<OutstandingMenu />, "Outstandings") },
      { label: "Statistics", hotkey: "T", onSelect: () => app.push(<Statistics />, "Statistics") },
      { label: "Cost Centre Summary", hotkey: "E", onSelect: () => app.push(<CostCentreSummary />, "Cost Centre Summary") },
      { label: "Foreign Currency Position", hotkey: "X", onSelect: () => app.push(<ForexPosition />, "Foreign Currency Position") },
      { label: "Budgets", hotkey: "B", onSelect: () => app.push(<Budgets />, "Budgets") },
      { label: "Payroll", hotkey: "Y", onSelect: () => app.push(<Payroll />, "Payroll") },
      { label: "", gap: true },
      { label: "Quit", hotkey: "Q", onSelect: () => app.pop() },
    ]} />
  );
}

function StatutoryReports() {
  const app = useApp();
  return (
    <SubMenu title="Statutory Reports" items={[
      { label: "GST Reports", hotkey: "G", onSelect: () => app.push(<GstMenu />, "GST Reports") },
      { label: "", gap: true },
      { label: "Quit", hotkey: "Q", onSelect: () => app.pop() },
    ]} />
  );
}

function GroupSummaryPick({ vouchers }: { vouchers?: boolean }) {
  const app = useApp();
  return (
    <div className="form narrow" data-form>
      <Field label="Name of Group">
        <Picker autoFocus title="List of Groups" value={null} options={app.groups.map((g) => ({ id: g.id, name: g.name, hint: g.parent_id ? "" : "Primary" }))}
          onChange={async (id) => { const g = app.groups.find((x) => x.id === id); if (!g) return; if (vouchers) { const ids = await api.groupVoucherIds(g.id, app.period.from, app.period.to); app.push(<DayBook ids={ids} title={`Group Vouchers: ${g.name}`} />, "Group Vouchers"); return; } app.push(<TrialBalance group={g.id} title={`Group Summary: ${g.name}`} />, "Group Summary"); }} />
      </Field>
    </div>
  );
}

/** Closing balances of the cash and bank groups with their ledgers. */
function CashBankSummary() {
  const app = useApp();
  const active = useActive();
  const [rows, setRows] = useState<(Row & { indent: boolean })[]>([]);
  useEffect(() => {
    if (!active) return;
    (async () => {
      const out: (Row & { indent: boolean })[] = [];
      for (const n of ["Cash-in-Hand", "Bank Accounts", "Bank OD A/c"]) {
        const g = app.groups.find((x) => x.name === n);
        if (!g) continue;
        const ls = (await api.trialBalance(app.period.from, app.period.to, g.id)).filter((x) => x.kind === "ledger");
        if (!ls.length) continue;
        const sum = (f: (b: Row["bal"]) => number) => ls.reduce((s, x) => s + f(x.bal), 0);
        out.push({ kind: "group", id: g.id, name: n, indent: false, bal: { opening: sum((b) => b.opening), debit: sum((b) => b.debit), credit: sum((b) => b.credit), closing: sum((b) => b.closing) } });
        out.push(...ls.map((x) => ({ ...x, indent: true })));
      }
      setRows(out);
    })().catch((e) => app.notify(errText(e), "error"));
  }, [active, app.period, app.groups]);
  const top = rows.filter((x) => !x.indent);
  useReportKeys("Cash/Bank Summary", () => [["Particulars", "Debit", "Credit", "Closing"], ...rows.map((x) => [x.name, csvAmt(x.bal.debit), csvAmt(x.bal.credit), csvAmt(x.bal.closing)])]);
  return (
    <div className="report">
      <h2 className="report-title">Cash/Bank Summary <span className="muted">{showDate(app.period.from)} to {showDate(app.period.to)}</span></h2>
      <Table rows={rows} empty="No cash or bank ledgers" rowClass={(x) => (x.indent ? "sub" : "strong")} cols={[
        { head: "Particulars", cell: (x) => (x.indent ? <i>{x.name}</i> : x.name) },
        { head: "Debit", cell: (x) => fmt(x.bal.debit, true), num: true, width: "150px" },
        { head: "Credit", cell: (x) => fmt(x.bal.credit, true), num: true, width: "150px" },
        { head: "Closing Balance", cell: (x) => drcr(x.bal.closing), num: true, width: "160px" },
      ]} foot={["Grand Total", fmt(top.reduce((s, x) => s + x.bal.debit, 0)), fmt(top.reduce((s, x) => s + x.bal.credit, 0)), drcr(top.reduce((s, x) => s + x.bal.closing, 0))]} />
      <ReportHint />
    </div>
  );
}

/** Voucher register: one line per month with voucher counts; Enter opens the Day Book for that month. */
export function Register({ base }: { base: string }) {
  const app = useApp();
  const active = useActive();
  const [rows, setRows] = useState<DayBookRow[]>([]);
  useEffect(() => {
    if (active) api.dayBook(app.period.from, app.period.to, null).then((r) => setRows(r.filter((x) => x.base_type === base))).catch((e) => app.notify(errText(e), "error"));
  }, [active, app.period]);
  const months = monthRanges(app.period.from, app.period.to).map((m) => {
    const inM = rows.filter((x) => x.date >= m.from && x.date <= m.to);
    return { ...m, total: inM.filter((x) => !x.cancelled).length, cancelled: inM.filter((x) => x.cancelled).length, amount: inM.filter((x) => !x.cancelled).reduce((s, x) => s + x.amount, 0) };
  });
  useReportKeys(`${base} Register`, () => [["Month", "Total Vouchers", "Cancelled", "Amount"], ...months.map((m) => [m.label, m.total, m.cancelled, csvAmt(m.amount)])]);
  return (
    <div className="report">
      <h2 className="report-title">{base} Register <span className="muted">{showDate(app.period.from)} to {showDate(app.period.to)}</span></h2>
      <Table rows={months} cols={[
        { head: "Particulars", cell: (m) => m.label },
        { head: "Total Vouchers", cell: (m) => m.total || "", num: true, width: "140px" },
        { head: "(cancelled)", cell: (m) => m.cancelled || "", num: true, width: "120px" },
        { head: "Amount", cell: (m) => fmt(m.amount, true), num: true, width: "150px" },
      ]} onEnter={(m) => app.push(<DayBook range={{ from: m.from, to: m.to }} base={base} title={`${base} Register: ${m.label}`} />, m.label)}
      foot={["Grand Total", String(months.reduce((s, m) => s + m.total, 0)), String(months.reduce((s, m) => s + m.cancelled, 0)), fmt(months.reduce((s, m) => s + m.amount, 0))]} />
      <ReportHint more="Enter: vouchers of the month" />
    </div>
  );
}

/** Counts of vouchers by type and of masters, as Tally's Statistics shows them. */
function Statistics() {
  const app = useApp();
  const active = useActive();
  const [rows, setRows] = useState<DayBookRow[]>([]);
  useEffect(() => {
    if (active) api.dayBook(app.period.from, app.period.to, null).then(setRows).catch((e) => app.notify(errText(e), "error"));
  }, [active, app.period]);
  const types: VoucherType[] = [...app.vtypes].sort((a, b) => a.name.localeCompare(b.name));
  const count = (t: VoucherType) => rows.filter((r) => r.voucher_type === t.name && !r.cancelled).length;
  const total = types.reduce((s, t) => s + count(t), 0);
  const masters: [string, number][] = [["Groups", app.groups.length], ["Ledgers", app.ledgers.length], ["Stock Groups", app.inv.groups.length], ["Stock Items", app.inv.items.length],
    ["Voucher Types", app.vtypes.length], ["Units", app.inv.units.length], ["Currencies", app.currencies.length]];
  return (
    <div className="report">
      <h2 className="report-title">Statistics <span className="muted">{showDate(app.period.from)} to {showDate(app.period.to)}</span></h2>
      <div className="stats">
        <Table rows={types} cols={[{ head: "Types of Vouchers", cell: (t) => t.name }, { head: "Count", cell: (t) => count(t), num: true, width: "100px" }]} foot={["Total", String(total)]} />
        <Table rows={masters} cols={[{ head: "Types of Accounts", cell: (m) => m[0] }, { head: "Count", cell: (m) => m[1], num: true, width: "100px" }]} />
      </div>
      <ReportHint />
    </div>
  );
}

export { Outstanding };
