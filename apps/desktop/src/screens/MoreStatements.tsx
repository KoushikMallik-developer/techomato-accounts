// Inventory and verification statements from Tally's Display More Reports, built from stored data only.
import { useEffect, useState } from "react";
import { api, errText, Bom, DayBookRow, GodownStock, StockSummaryRow } from "../api";
import { useApp, useActive } from "../context";
import { SubMenu } from "../components/SubMenu";
import { Table } from "../components/Table";
import { Picker } from "../components/Picker";
import { Field } from "../components/Form";
import { useReportKeys, ReportHint, csvAmt } from "../components/ReportKeys";
import { fmt, fmtQty, showDate } from "../format";
import { DayBook } from "./DayBook";
import { Outstanding } from "./Outstanding";
import { ItemVouchers, GodownSummary, StockSummary } from "./InventoryReports";
import { Manufacturing } from "./Manufacturing";
import { Register } from "./MoreReports";

export function InventoryBooks() {
  const app = useApp();
  return (
    <SubMenu title="Inventory Books" items={[
      { label: "Summary", heading: true },
      { label: "Stock Item", hotkey: "I", onSelect: () => app.push(<ItemPick />, "Select Stock Item") },
      { label: "Godowns", hotkey: "G", onSelect: () => app.push(<GodownSummary />, "Godown Summary") },
      { label: "Stock Summary", hotkey: "S", onSelect: () => app.push(<StockSummary />, "Stock Summary") },
      { label: "Stock Group Summary", hotkey: "R", onSelect: () => app.push(<StockGroupSummary />, "Stock Group Summary") },
      { label: "Registers", heading: true },
      { label: "Stock Transfer Journal Register", hotkey: "T", onSelect: () => app.push(<Register base="Stock Journal" />, "Stock Journal Register") },
      { label: "Manufacturing (BOM & Production)", hotkey: "M", onSelect: () => app.push(<Manufacturing />, "Manufacturing") },
      { label: "", gap: true },
      { label: "Quit", hotkey: "Q", onSelect: () => app.pop() },
    ]} />
  );
}

function ItemPick({ then }: { then?: (id: number, name: string, unit: string) => void }) {
  const app = useApp();
  return (
    <div className="form narrow" data-form>
      <Field label="Name of Item">
        <Picker autoFocus title="List of Stock Items" value={null} options={app.inv.items.map((i) => ({ id: i.id, name: i.name, hint: i.group_name ?? "" }))}
          onChange={(id) => { const i = app.inv.items.find((x) => x.id === id); if (!i) return; if (then) then(i.id, i.name, i.unit); else app.push(<ItemVouchers itemId={i.id} name={i.name} unit={i.unit} />, i.name); }} />
      </Field>
    </div>
  );
}

function StockGroupSummary() {
  const app = useApp();
  const active = useActive();
  const [rows, setRows] = useState<StockSummaryRow[]>([]);
  useEffect(() => { if (active) api.stockSummary(app.period.from, app.period.to).then(setRows).catch((e) => app.notify(errText(e), "error")); }, [active, app.period]);
  const groups = [...new Set(rows.map((r) => r.group || "Primary"))].map((g) => {
    const rs = rows.filter((r) => (r.group || "Primary") === g);
    const sum = (f: (r: StockSummaryRow) => number) => rs.reduce((s, r) => s + f(r), 0);
    return { name: g, items: rs.length, opening: sum((r) => r.opening.value), inward: sum((r) => r.inward_value), closing: sum((r) => r.closing.value) };
  });
  useReportKeys("Stock Group Summary", () => [["Group", "Items", "Opening Value", "Inward Value", "Closing Value"], ...groups.map((g) => [g.name, g.items, csvAmt(g.opening), csvAmt(g.inward), csvAmt(g.closing)])]);
  return (
    <div className="report">
      <h2 className="report-title">Stock Group Summary <span className="muted">{showDate(app.period.from)} to {showDate(app.period.to)}</span></h2>
      <Table rows={groups} empty="No stock items" cols={[
        { head: "Particulars", cell: (g) => g.name },
        { head: "Items", cell: (g) => g.items, num: true, width: "90px" },
        { head: "Opening Value", cell: (g) => fmt(g.opening, true), num: true, width: "150px" },
        { head: "Inward Value", cell: (g) => fmt(g.inward, true), num: true, width: "150px" },
        { head: "Closing Value", cell: (g) => fmt(g.closing, true), num: true, width: "150px" },
      ]} foot={["Grand Total", "", fmt(groups.reduce((s, g) => s + g.opening, 0)), fmt(groups.reduce((s, g) => s + g.inward, 0)), fmt(groups.reduce((s, g) => s + g.closing, 0))]} />
      <ReportHint />
    </div>
  );
}

export function StatementsOfInventory() {
  const app = useApp();
  return (
    <SubMenu title="Statements of Inventory" items={[
      { label: "Stock", heading: true },
      { label: "Stock Query", hotkey: "T", onSelect: () => app.push(<ItemPick then={(id, name, unit) => app.push(<StockQuery itemId={id} name={name} unit={unit} />, `Stock Query: ${name}`)} />, "Select Stock Item") },
      { label: "", gap: true },
      { label: "Movement Analysis", hotkey: "M", onSelect: () => app.push(<MovementAnalysis />, "Movement Analysis") },
      { label: "Cost Estimation", hotkey: "O", onSelect: () => app.push(<CostEstimation />, "Cost Estimation") },
      { label: "Reorder Status", hotkey: "R", onSelect: () => app.push(<StockSummary reorderOnly />, "Reorder Status") },
      { label: "", gap: true },
      { label: "Quit", hotkey: "Q", onSelect: () => app.pop() },
    ]} />
  );
}

/** One item: closing stock, rate and value, with its quantity in each godown. */
function StockQuery({ itemId, name, unit }: { itemId: number; name: string; unit: string }) {
  const app = useApp();
  const active = useActive();
  const [row, setRow] = useState<StockSummaryRow | null>(null);
  const [gd, setGd] = useState<GodownStock[]>([]);
  useEffect(() => {
    if (!active) return;
    Promise.all([api.stockSummary(app.period.from, app.period.to), api.godownSummary(app.period.to)])
      .then(([s, g]) => { setRow(s.find((x) => x.item_id === itemId) ?? null); setGd(g.filter((x) => x.item_id === itemId)); })
      .catch((e) => app.notify(errText(e), "error"));
  }, [active, app.period, itemId]);
  const dec = row?.unit_decimals ?? 0;
  return (
    <div className="report">
      <h2 className="report-title">Stock Query: {name} <span className="muted">as at {showDate(app.period.to)}</span></h2>
      {row && <table className="grid"><tbody>
        <tr><td>Closing quantity</td><td className="num">{fmtQty(row.closing.qty, unit, dec)}</td></tr>
        <tr><td>Closing value</td><td className="num">{fmt(row.closing.value)}</td></tr>
        <tr><td>Rate</td><td className="num">{row.closing.qty > 0 ? fmt(Math.round((row.closing.value * 1000) / row.closing.qty)) : ""}</td></tr>
        <tr><td>Reorder level</td><td className="num">{row.reorder_level ? fmtQty(row.reorder_level, unit, dec) : "-"}</td></tr>
      </tbody></table>}
      <Table rows={gd} empty="No godown stock" cols={[{ head: "Godown", cell: (g) => g.godown }, { head: "Quantity", cell: (g) => fmtQty(g.qty, unit, dec), num: true, width: "170px" }]} />
      <ReportHint />
    </div>
  );
}

function MovementAnalysis() {
  const app = useApp();
  const active = useActive();
  const [rows, setRows] = useState<StockSummaryRow[]>([]);
  useEffect(() => { if (active) api.stockSummary(app.period.from, app.period.to).then((r) => setRows(r.filter((x) => x.inward_qty || x.outward_qty))).catch((e) => app.notify(errText(e), "error")); }, [active, app.period]);
  const q = (r: StockSummaryRow, v: number) => fmtQty(v, r.unit, r.unit_decimals);
  return (
    <div className="report">
      <h2 className="report-title">Movement Analysis <span className="muted">{showDate(app.period.from)} to {showDate(app.period.to)}</span></h2>
      <Table rows={rows} empty="No stock movement in this period" cols={[
        { head: "Particulars", cell: (r) => r.name },
        { head: "Inward Qty", cell: (r) => q(r, r.inward_qty), num: true, width: "140px" },
        { head: "Inward Value", cell: (r) => fmt(r.inward_value, true), num: true, width: "140px" },
        { head: "Outward Qty", cell: (r) => q(r, r.outward_qty), num: true, width: "140px" },
      ]} />
      <ReportHint />
    </div>
  );
}

/** Cost of making one batch of each finished item: component quantities at today's closing rates. */
function CostEstimation() {
  const app = useApp();
  const active = useActive();
  const [boms, setBoms] = useState<Bom[]>([]);
  const [sum, setSum] = useState<StockSummaryRow[]>([]);
  useEffect(() => {
    if (active) Promise.all([api.boms(), api.stockSummary(app.period.from, app.period.to)]).then(([b, s]) => { setBoms(b); setSum(s); }).catch((e) => app.notify(errText(e), "error"));
  }, [active, app.period]);
  const rate = (id: number) => { const r = sum.find((x) => x.item_id === id); return r && r.closing.qty > 0 ? (r.closing.value * 1000) / r.closing.qty : 0; };
  const rows = boms.map((b) => {
    const cost = Math.round(b.components.reduce((s, c) => s + (c.qty / 1000) * rate(c.item_id), 0));
    return { name: app.inv.items.find((i) => i.id === b.finished_item_id)?.name ?? "?", out: b.output_qty, cost, unit: cost && b.output_qty ? Math.round((cost * 1000) / b.output_qty) : 0 };
  });
  return (
    <div className="report">
      <h2 className="report-title">Cost Estimation <span className="muted">components at closing rates, {showDate(app.period.to)}</span></h2>
      <Table rows={rows} empty="No bills of material" cols={[
        { head: "Finished item", cell: (r) => r.name },
        { head: "Batch qty", cell: (r) => fmtQty(r.out, "", 3).trim(), num: true, width: "120px" },
        { head: "Batch cost", cell: (r) => fmt(r.cost), num: true, width: "150px" },
        { head: "Cost per unit", cell: (r) => fmt(r.unit), num: true, width: "150px" },
      ]} />
      <ReportHint />
    </div>
  );
}

export function AnalysisMenu() {
  const app = useApp();
  return (
    <SubMenu title="Analysis & Verification" items={[
      { label: "Data Analysis", hotkey: "D", onSelect: () => app.push(<DataAnalysis />, "Data Analysis") },
      { label: "", gap: true },
      { label: "Quit", hotkey: "Q", onSelect: () => app.pop() },
    ]} />
  );
}

/** The checks that can be answered from stored vouchers and balances. */
function DataAnalysis() {
  const app = useApp();
  const items: [string, () => void][] = [
    ["Verification of Balances", () => app.push(<BalanceCheck />, "Verification of Balances")],
    ["Pending Advances (on-account receipts and payments)", () => app.push(<AdvanceChoice />, "Pending Advances")],
    ["Repeated Transactions", () => app.push(<Repeated />, "Repeated Transactions")],
    ["Cash Withdrawals / Deposits to Bank", () => app.push(<DayBook base="Contra" title="Cash Withdrawals / Deposits to Bank" />, "Cash Withdrawals / Deposits")],
    ["Transactions on Holiday (Sundays)", () => app.push(<DayBook title="Transactions on Holiday" only={(r) => new Date(`${r.date}T00:00:00`).getDay() === 0} />, "Transactions on Holiday")],
    ["Highest and Lowest Value Transactions", () => app.push(<HighLow />, "Highest and Lowest Value Transactions")],
  ];
  return <SubMenu title="Data Analysis" items={[...items.map(([label, run], i) => ({ label, hotkey: String(i + 1), onSelect: run })), { label: "", gap: true }, { label: "Quit", hotkey: "Q", onSelect: () => app.pop() }]} />;
}

function AdvanceChoice() {
  const app = useApp();
  return <SubMenu title="Pending Advances" items={[
    { label: "Receivables (advance from customers)", hotkey: "R", onSelect: () => app.push(<Outstanding receivables advancesOnly />, "Pending Advances") },
    { label: "Payables (advance to suppliers)", hotkey: "P", onSelect: () => app.push(<Outstanding receivables={false} advancesOnly />, "Pending Advances") },
    { label: "", gap: true }, { label: "Quit", hotkey: "Q", onSelect: () => app.pop() },
  ]} />;
}

function BalanceCheck() {
  const app = useApp();
  const active = useActive();
  const [t, setT] = useState<{ dr: number; cr: number } | null>(null);
  useEffect(() => {
    if (active) api.trialBalance(app.period.from, app.period.to, null).then((rows) => setT({ dr: rows.reduce((s, r) => s + (r.bal.closing > 0 ? r.bal.closing : 0), 0), cr: rows.reduce((s, r) => s + (r.bal.closing < 0 ? -r.bal.closing : 0), 0) })).catch((e) => app.notify(errText(e), "error"));
  }, [active, app.period]);
  return (
    <div className="report">
      <h2 className="report-title">Verification of Balances <span className="muted">as at {showDate(app.period.to)}</span></h2>
      {t && <table className="grid"><tbody>
        <tr><td>Total debit balances</td><td className="num">{fmt(t.dr)}</td></tr>
        <tr><td>Total credit balances</td><td className="num">{fmt(t.cr)}</td></tr>
        <tr className={t.dr === t.cr ? "" : "unbalanced"}><td>Difference</td><td className="num">{t.dr === t.cr ? "None: the books balance" : fmt(Math.abs(t.dr - t.cr))}</td></tr>
      </tbody></table>}
      <ReportHint />
    </div>
  );
}

function useBook() {
  const app = useApp();
  const active = useActive();
  const [rows, setRows] = useState<DayBookRow[]>([]);
  useEffect(() => { if (active) api.dayBook(app.period.from, app.period.to, null).then((r) => setRows(r.filter((x) => !x.cancelled))).catch((e) => app.notify(errText(e), "error")); }, [active, app.period]);
  return rows;
}

function Repeated() {
  const app = useApp();
  const rows = useBook();
  const key = (r: DayBookRow) => `${r.voucher_type}|${r.particulars}|${r.amount}`;
  const counts = new Map<string, number>();
  rows.forEach((r) => counts.set(key(r), (counts.get(key(r)) ?? 0) + 1));
  const rep = rows.filter((r) => (counts.get(key(r)) ?? 0) > 1);
  return (
    <div className="report">
      <h2 className="report-title">Repeated Transactions <span className="muted">same type, party and amount</span></h2>
      <Table rows={rep} empty="No repeated transactions" cols={[
        { head: "Date", cell: (r) => showDate(r.date), width: "110px" }, { head: "Particulars", cell: (r) => r.particulars },
        { head: "Vch Type", cell: (r) => r.voucher_type, width: "120px" }, { head: "Vch No.", cell: (r) => r.number, width: "90px" },
        { head: "Amount", cell: (r) => fmt(r.amount), num: true, width: "140px" },
      ]} />
      <ReportHint />
      <span hidden>{app.company?.name}</span>
    </div>
  );
}

function HighLow() {
  const rows = useBook();
  const sorted = [...rows].sort((a, b) => b.amount - a.amount);
  const high = sorted.slice(0, 5), low = sorted.slice(-5).reverse().filter((r) => !high.includes(r));
  const cols = [
    { head: "Date", cell: (r: DayBookRow) => showDate(r.date), width: "110px" }, { head: "Particulars", cell: (r: DayBookRow) => r.particulars },
    { head: "Vch Type", cell: (r: DayBookRow) => r.voucher_type, width: "120px" }, { head: "Amount", cell: (r: DayBookRow) => fmt(r.amount), num: true, width: "140px" },
  ];
  return (
    <div className="report">
      <h2 className="report-title">Highest Value Transactions</h2>
      <Table rows={high} empty="No transactions" cols={cols} />
      <h2 className="report-title">Lowest Value Transactions</h2>
      <Table rows={low} empty="No transactions" cols={cols} />
      <ReportHint />
    </div>
  );
}
