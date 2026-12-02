// Inventory books: Stock Summary (drill to item movements), Godown Summary, Reorder Status.
import { useEffect, useState } from "react";
import { Manufacturing } from "./Manufacturing";
import { api, errText, GodownStock, ItemVoucherRow, StockSummaryRow } from "../api";
import { useApp, useActive } from "../context";
import { Menu } from "../components/Menu";
import { Table } from "../components/Table";
import { fmt, fmtQty, showDate } from "../format";
import { VoucherEntry } from "./VoucherEntry";
import { useReportKeys, ReportHint, csvAmt } from "../components/ReportKeys";

export function InventoryMenu() {
  const app = useApp();
  return (
    <div className="split">
      <div className="panel info">
        <h2>Inventory Books</h2>
        <p>Closing stock is valued per item by its costing method (average cost or FIFO) and flows into the Profit & Loss account and Balance Sheet.</p>
      </div>
      <Menu title="Inventory" items={[
        { label: "Stock Summary", hotkey: "S", onSelect: () => app.push(<StockSummary />, "Stock Summary") },
        { label: "Godown Summary", hotkey: "G", onSelect: () => app.push(<GodownSummary />, "Godown Summary") },
        { label: "Manufacturing (BOM & Production)", hotkey: "M", onSelect: () => app.push(<Manufacturing />, "Manufacturing") },
        { label: "Reorder Status", hotkey: "R", onSelect: () => app.push(<StockSummary reorderOnly />, "Reorder Status") },
      ]} />
    </div>
  );
}

const q = (r: StockSummaryRow, v: number) => fmtQty(v, r.unit, r.unit_decimals);
const rate = (qty: number, value: number) => (qty > 0 ? fmt(Math.round((value * 1000) / qty)) : "");

export function StockSummary({ reorderOnly }: { reorderOnly?: boolean }) {
  const app = useApp();
  const active = useActive();
  const [rows, setRows] = useState<StockSummaryRow[]>([]);
  const [detailed, setDetailed] = useState(!reorderOnly);
  useEffect(() => { if (active) api.stockSummary(app.period.from, app.period.to).then(setRows).catch((e) => app.notify(errText(e), "error")); }, [active, app.period]);
  const shown = reorderOnly ? rows.filter((r) => r.reorder_level > 0 && r.closing.qty < r.reorder_level) : rows.filter((r) => r.opening.qty || r.inward_qty || r.outward_qty || r.closing.qty);
  const title = reorderOnly ? "Reorder Status" : "Stock Summary";
  useReportKeys(title, () => [["Item", "Group", "Unit", "Opening Qty", "Opening Value", "Inward Qty", "Inward Value", "Outward Qty", "Closing Qty", "Closing Rate", "Closing Value", "Reorder Level"],
    ...shown.map((r) => [r.name, r.group, r.unit, r.opening.qty / 1000, csvAmt(r.opening.value), r.inward_qty / 1000, csvAmt(r.inward_value), r.outward_qty / 1000, r.closing.qty / 1000, rate(r.closing.qty, r.closing.value).replace(/,/g, ""), csvAmt(r.closing.value), r.reorder_level / 1000])],
    { "Alt+F1": () => setDetailed((d) => !d) });
  const total = shown.reduce((s, r) => s + r.closing.value, 0);

  return (
    <div className="report">
      <h2 className="report-title">{title} <span className="muted">{showDate(app.period.from)} to {showDate(app.period.to)}</span></h2>
      <Table<StockSummaryRow>
        rows={shown}
        rowClass={(r) => (r.reorder_level > 0 && r.closing.qty < r.reorder_level ? "overdue" : "")}
        cols={reorderOnly ? [
          { head: "Item", cell: (r) => r.name },
          { head: "Closing stock", cell: (r) => q(r, r.closing.qty), num: true },
          { head: "Reorder level", cell: (r) => q(r, r.reorder_level), num: true },
          { head: "Shortfall", cell: (r) => q(r, r.reorder_level - r.closing.qty), num: true },
        ] : detailed ? [
          { head: "Particulars", cell: (r) => <>{r.name}{r.group && <span className="muted small"> · {r.group}</span>}</> },
          { head: "Opening", cell: (r) => q(r, r.opening.qty), num: true },
          { head: "Op. value", cell: (r) => fmt(r.opening.value, true), num: true },
          { head: "Inward", cell: (r) => (r.inward_qty ? q(r, r.inward_qty) : ""), num: true },
          { head: "In. value", cell: (r) => fmt(r.inward_value, true), num: true },
          { head: "Outward", cell: (r) => (r.outward_qty ? q(r, r.outward_qty) : ""), num: true },
          { head: "Closing", cell: (r) => q(r, r.closing.qty), num: true },
          { head: "Rate", cell: (r) => rate(r.closing.qty, r.closing.value), num: true },
          { head: "Value", cell: (r) => fmt(r.closing.value), num: true },
        ] : [
          { head: "Particulars", cell: (r) => r.name },
          { head: "Quantity", cell: (r) => q(r, r.closing.qty), num: true },
          { head: "Rate", cell: (r) => rate(r.closing.qty, r.closing.value), num: true },
          { head: "Value", cell: (r) => fmt(r.closing.value), num: true },
        ]}
        onEnter={(r) => app.push(<ItemVouchers itemId={r.item_id} name={r.name} unit={r.unit} />, r.name)}
        foot={reorderOnly ? undefined : detailed ? ["Grand Total", "", fmt(shown.reduce((s, r) => s + r.opening.value, 0)), "", fmt(shown.reduce((s, r) => s + r.inward_value, 0)), "", "", "", fmt(total)] : ["Grand Total", "", "", fmt(total)]}
        empty={reorderOnly ? "No items below their reorder level" : "No stock movements"}
      />
      <ReportHint more={reorderOnly ? undefined : "Alt+F1 detailed/condensed"} />
    </div>
  );
}

export function ItemVouchers({ itemId, name, unit }: { itemId: number; name: string; unit: string }) {
  const app = useApp();
  const active = useActive();
  const [rows, setRows] = useState<ItemVoucherRow[]>([]);
  useEffect(() => { if (active) api.itemVouchers(itemId, app.period.from, app.period.to).then(setRows).catch((e) => app.notify(errText(e), "error")); }, [active, app.period, itemId]);
  useReportKeys(`Stock Item ${name}`, () => [["Date", "Particulars", "Vch Type", "Vch No.", "Godown", "Inward", "Outward", "Rate", "Value"],
    ...rows.map((r) => [r.date, r.party, r.voucher_type, r.number, r.godown, r.qty > 0 ? r.qty / 1000 : "", r.qty < 0 ? -r.qty / 1000 : "", csvAmt(r.rate), csvAmt(r.amount)])]);
  return (
    <div className="report">
      <h2 className="report-title">Stock Item: {name} <span className="muted">{showDate(app.period.from)} to {showDate(app.period.to)}</span></h2>
      <Table rows={rows} cols={[
        { head: "Date", cell: (r) => showDate(r.date), width: "110px" },
        { head: "Particulars", cell: (r) => r.party },
        { head: "Vch Type", cell: (r) => r.voucher_type, width: "120px" },
        { head: "Vch No.", cell: (r) => r.number, width: "80px" },
        { head: "Godown", cell: (r) => r.godown, width: "140px" },
        { head: "Inward", cell: (r) => (r.qty > 0 ? fmtQty(r.qty, unit) : ""), num: true },
        { head: "Outward", cell: (r) => (r.qty < 0 ? fmtQty(-r.qty, unit) : ""), num: true },
        { head: "Rate", cell: (r) => fmt(r.rate), num: true },
        { head: "Value", cell: (r) => fmt(r.amount), num: true },
      ]} onEnter={(r) => app.push(<VoucherEntry typeId={0} voucherId={r.voucher_id} />, "Voucher Alteration")} />
      <ReportHint />
    </div>
  );
}

export function GodownSummary() {
  const app = useApp();
  const active = useActive();
  const [rows, setRows] = useState<GodownStock[]>([]);
  useEffect(() => { if (active) api.godownSummary(app.period.to).then(setRows).catch((e) => app.notify(errText(e), "error")); }, [active, app.period]);
  useReportKeys("Godown Summary", () => [["Godown", "Item", "Quantity", "Unit"], ...rows.map((r) => [r.godown, r.item, r.qty / 1000, r.unit])]);
  return (
    <div className="report">
      <h2 className="report-title">Godown Summary <span className="muted">as at {showDate(app.period.to)}</span></h2>
      <Table rows={rows} cols={[
        { head: "Godown", cell: (r) => r.godown, width: "220px" },
        { head: "Item", cell: (r) => r.item },
        { head: "Quantity", cell: (r) => fmtQty(r.qty, r.unit), num: true },
      ]} onEnter={(r) => app.push(<ItemVouchers itemId={r.item_id} name={r.item} unit={r.unit} />, r.item)} empty="No stock" />
      <ReportHint />
    </div>
  );
}
