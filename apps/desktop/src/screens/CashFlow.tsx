// Cash Flow: monthly inflow, outflow and closing balance of the Cash-in-Hand and Bank Accounts groups.
// Built from the trial balance per month; a Contra between cash and bank counts on both sides, as in Tally.
import { useEffect, useState } from "react";
import { api, errText } from "../api";
import { useApp, useActive } from "../context";
import { Table } from "../components/Table";
import { useReportKeys, ReportHint, csvAmt } from "../components/ReportKeys";
import { fmt, showDate } from "../format";
import { monthRanges } from "../months";

interface Month { label: string; inflow: number; outflow: number; closing: number }
export function CashFlow() {
  const app = useApp();
  const active = useActive();
  const [rows, setRows] = useState<Month[]>([]);
  useEffect(() => {
    if (!active) return;
    (async () => {
      const gids = app.groups.filter((g) => g.name === "Cash-in-Hand" || g.name === "Bank Accounts").map((g) => g.id);
      const out: Month[] = [];
      for (const mr of monthRanges(app.period.from, app.period.to)) {
        const parts = await Promise.all(gids.map((g) => api.trialBalance(mr.from, mr.to, g)));
        const sum = (f: (b: { debit: number; credit: number; closing: number }) => number) => parts.flat().filter((r) => r.kind === "ledger").reduce((s, r) => s + f(r.bal), 0);
        out.push({ label: mr.label, inflow: sum((b) => b.debit), outflow: sum((b) => b.credit), closing: sum((b) => b.closing) });
      }
      setRows(out);
    })().catch((e) => app.notify(errText(e), "error"));
  }, [active, app.period, app.groups]);
  useReportKeys("Cash Flow", () => [["Particulars", "Inflow", "Outflow", "Closing Balance"], ...rows.map((r) => [r.label, csvAmt(r.inflow), csvAmt(r.outflow), csvAmt(r.closing)])]);
  const tot = (f: (r: Month) => number) => rows.reduce((s, r) => s + f(r), 0);
  return (
    <div className="report">
      <h2 className="report-title">Cash Flow <span className="muted">{showDate(app.period.from)} to {showDate(app.period.to)}</span></h2>
      <Table rows={rows} cols={[
        { head: "Particulars", cell: (r) => r.label },
        { head: "Inflow", cell: (r) => fmt(r.inflow, true), num: true, width: "150px" },
        { head: "Outflow", cell: (r) => fmt(r.outflow, true), num: true, width: "150px" },
        { head: "Closing Balance", cell: (r) => fmt(r.closing), num: true, width: "160px" },
      ]} foot={["Grand Total", fmt(tot((r) => r.inflow)), fmt(tot((r) => r.outflow)), fmt(rows[rows.length - 1]?.closing ?? 0)]} />
      <ReportHint />
    </div>
  );
}
