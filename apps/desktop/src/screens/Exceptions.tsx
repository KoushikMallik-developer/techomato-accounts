// Exception reports: books that look wrong on their face. Nothing here changes data.
import { useEffect, useState } from "react";
import { api, errText, Row } from "../api";
import { useApp, useActive } from "../context";
import { SubMenu } from "../components/SubMenu";
import { Table } from "../components/Table";
import { useReportKeys, ReportHint, csvAmt } from "../components/ReportKeys";
import { drcr, fmt, fmtQty, showDate } from "../format";
import { DayBook } from "./DayBook";
import { Outstanding } from "./Outstanding";

export function ExceptionMenu() {
  const app = useApp();
  return (
    <SubMenu title="Exception Reports" items={[
      { label: "Registers", heading: true },
      { label: "Optional Vouchers", hotkey: "O", onSelect: () => app.push(<DayBook title="Optional Voucher Register" only={(r) => r.optional} />, "Optional Voucher Register") },
      { label: "Cancelled Vouchers", hotkey: "C", onSelect: () => app.push(<DayBook title="Cancelled Voucher Register" only={(r) => r.cancelled} />, "Cancelled Voucher Register") },
      { label: "Post-Dated Vouchers", hotkey: "T", onSelect: () => app.push(<DayBook title="Post-Dated Voucher Register" only={(r) => r.post_dated} />, "Post-Dated Voucher Register") },
      { label: "Reports", heading: true },
      { label: "Negative Ledgers", hotkey: "L", onSelect: () => app.push(<NegativeLedgers />, "Negative Ledgers") },
      { label: "Negative Stock", hotkey: "S", onSelect: () => app.push(<NegativeStock />, "Negative Stock") },
      { label: "", gap: true },
      { label: "Overdue Receivables", hotkey: "D", onSelect: () => app.push(<Outstanding receivables overdueOnly />, "Overdue Receivables") },
      { label: "Overdue Payables", hotkey: "P", onSelect: () => app.push(<Outstanding receivables={false} overdueOnly />, "Overdue Payables") },
      { label: "", gap: true },
      { label: "Quit", hotkey: "Q", onSelect: () => app.pop() },
    ]} />
  );
}

/** Cash, bank and debtors should not be in credit; creditors should not be in debit. */
const RULES: [string, "dr" | "cr"][] = [["Cash-in-Hand", "dr"], ["Bank Accounts", "dr"], ["Sundry Debtors", "dr"], ["Sundry Creditors", "cr"]];

function NegativeLedgers() {
  const app = useApp();
  const active = useActive();
  const [rows, setRows] = useState<(Row & { group: string })[]>([]);
  useEffect(() => {
    if (!active) return;
    (async () => {
      const out: (Row & { group: string })[] = [];
      for (const [name, side] of RULES) {
        const g = app.groups.find((x) => x.name === name);
        if (!g) continue;
        const rs = await api.trialBalance(app.period.from, app.period.to, g.id);
        out.push(...rs.filter((r) => r.kind === "ledger" && (side === "dr" ? r.bal.closing < 0 : r.bal.closing > 0)).map((r) => ({ ...r, group: name })));
      }
      setRows(out);
    })().catch((e) => app.notify(errText(e), "error"));
  }, [active, app.period, app.groups]);
  useReportKeys("Negative Ledgers", () => [["Ledger", "Group", "Closing Balance"], ...rows.map((r) => [r.name, r.group, csvAmt(r.bal.closing)])]);
  return (
    <div className="report">
      <h2 className="report-title">Negative Ledgers <span className="muted">as at {showDate(app.period.to)}</span></h2>
      <Table rows={rows} empty="No ledgers are on the wrong side" cols={[
        { head: "Ledger", cell: (r) => r.name },
        { head: "Group", cell: (r) => r.group, width: "180px" },
        { head: "Closing Balance", cell: (r) => drcr(r.bal.closing), num: true, width: "170px" },
      ]} />
      <ReportHint />
    </div>
  );
}

function NegativeStock() {
  const app = useApp();
  const active = useActive();
  const [rows, setRows] = useState<Awaited<ReturnType<typeof api.stockSummary>>>([]);
  useEffect(() => {
    if (active) api.stockSummary(app.period.from, app.period.to).then((r) => setRows(r.filter((x) => x.closing.qty < 0))).catch((e) => app.notify(errText(e), "error"));
  }, [active, app.period]);
  return (
    <div className="report">
      <h2 className="report-title">Negative Stock <span className="muted">as at {showDate(app.period.to)}</span></h2>
      <Table rows={rows} empty="No stock item has a negative closing quantity" cols={[
        { head: "Item", cell: (r) => r.name },
        { head: "Group", cell: (r) => r.group, width: "160px" },
        { head: "Closing Qty", cell: (r) => fmtQty(r.closing.qty, r.unit, r.unit_decimals), num: true, width: "160px" },
        { head: "Closing Value", cell: (r) => fmt(r.closing.value), num: true, width: "160px" },
      ]} />
      <ReportHint />
    </div>
  );
}
