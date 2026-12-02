// Funds Flow: where the money came from (sources) and where it went (applications) over the period.
// Built from the movement of each primary group between opening and closing (debit positive):
// a fall in an asset or a rise in a liability is a source, the reverse is an application;
// current assets and liabilities are netted into the change in working capital.
import { useEffect, useState } from "react";
import { api, errText } from "../api";
import { useApp, useActive } from "../context";
import { Table } from "../components/Table";
import { useReportKeys, ReportHint, csvAmt } from "../components/ReportKeys";
import { drcr, fmt, showDate } from "../format";

interface Line { name: string; source: number; application: number }

export function FundsFlow() {
  const app = useApp();
  const active = useActive();
  const [lines, setLines] = useState<Line[]>([]);
  const [wcRows, setWcRows] = useState<{ name: string; opening: number; closing: number }[]>([]);
  useEffect(() => {
    if (!active) return;
    api.trialBalance(app.period.from, app.period.to, null).then((rows) => {
      const nature = (id: number) => app.groups.find((g) => g.id === id)?.nature ?? "";
      let wc = 0, pl = 0;
      setWcRows(rows.filter((x) => x.kind === "group" && (x.name === "Current Assets" || x.name === "Current Liabilities")).map((x) => ({ name: x.name, opening: x.bal.opening, closing: x.bal.closing })));
      const out: Line[] = [];
      for (const r of rows.filter((x) => x.kind === "group")) {
        const d = r.bal.closing - r.bal.opening;
        if (r.name === "Current Assets" || r.name === "Current Liabilities") wc += d;
        else if (["Income", "Expenses"].includes(nature(r.id))) pl += d;
        else if (d !== 0) out.push({ name: r.name, source: d < 0 ? -d : 0, application: d > 0 ? d : 0 });
      }
      const res: Line[] = [];
      if (pl !== 0) res.push({ name: pl < 0 ? "Net Profit" : "Net Loss", source: pl < 0 ? -pl : 0, application: pl > 0 ? pl : 0 });
      res.push(...out);
      if (wc !== 0) res.push({ name: wc > 0 ? "Increase in Working Capital" : "Decrease in Working Capital", source: wc < 0 ? -wc : 0, application: wc > 0 ? wc : 0 });
      setLines(res);
    }).catch((e) => app.notify(errText(e), "error"));
  }, [active, app.period, app.groups]);
  useReportKeys("Funds Flow", () => [["Particulars", "Sources", "Applications"], ...lines.map((l) => [l.name, csvAmt(l.source), csvAmt(l.application)])]);
  const src = lines.reduce((s, l) => s + l.source, 0), app_ = lines.reduce((s, l) => s + l.application, 0);
  return (
    <div className="report">
      <h2 className="report-title">Funds Flow <span className="muted">{showDate(app.period.from)} to {showDate(app.period.to)}</span></h2>
      <Table rows={lines} cols={[
        { head: "Particulars", cell: (r) => r.name },
        { head: "Sources", cell: (r) => fmt(r.source, true), num: true, width: "160px" },
        { head: "Applications", cell: (r) => fmt(r.application, true), num: true, width: "160px" },
      ]} foot={["Total", fmt(src), fmt(app_)]} />
      {src !== app_ && <p className="warn-inline">Sources and applications differ by {fmt(Math.abs(src - app_))}: the opening balances do not tie out for this period.</p>}
      <h3 className="report-title">Working capital</h3>
      <Table rows={[...wcRows, { name: "Working Capital", opening: wcRows.reduce((s, r) => s + r.opening, 0), closing: wcRows.reduce((s, r) => s + r.closing, 0) }]} cols={[
        { head: "Particulars", cell: (r) => r.name },
        { head: "Opening Balance", cell: (r) => drcr(r.opening), num: true, width: "160px" },
        { head: "Closing Balance", cell: (r) => drcr(r.closing), num: true, width: "160px" },
        { head: "Wkg Cap Increase", cell: (r) => fmt(r.closing - r.opening), num: true, width: "160px" },
      ]} />
      <ReportHint />
    </div>
  );
}
