// Trial Balance (group = null) and Group Summary drill-down.
import { useEffect, useState } from "react";
import { api, errText, Row } from "../api";
import { useApp, useActive } from "../context";
import { Table } from "../components/Table";
import { drcr, fmt, showDate } from "../format";
import { LedgerVouchers } from "./LedgerReport";
import { useReportKeys, ReportHint, csvAmt } from "../components/ReportKeys";

export function TrialBalance({ group, title }: { group: number | null; title: string }) {
  const app = useApp();
  const active = useActive();
  const [rows, setRows] = useState<Row[]>([]);
  const [detailed, setDetailed] = useState(false);
  useEffect(() => {
    if (active) api.trialBalance(app.period.from, app.period.to, group).then(setRows).catch((e) => app.notify(errText(e), "error"));
  }, [active, app.period, group]);
  const sum = (f: (r: Row) => number) => rows.reduce((s, r) => s + f(r), 0);
  const closing = sum((r) => r.bal.closing);
  useReportKeys(title, () => [["Particulars", "Opening", "Debit", "Credit", "Closing"],
    ...rows.map((r) => [r.name, csvAmt(r.bal.opening), csvAmt(r.bal.debit), csvAmt(r.bal.credit), csvAmt(r.bal.closing)])],
    { "Alt+F1": () => setDetailed((d) => !d) });

  const drill = (r: Row) => r.id === 0 ? undefined : r.kind === "group"
    ? app.push(<TrialBalance group={r.id} title={`Group Summary: ${r.name}`} />, r.name)
    : app.push(<LedgerVouchers ledgerId={r.id} />, r.name);

  return (
    <div className="report">
      <h2 className="report-title">{title} <span className="muted">{showDate(app.period.from)} to {showDate(app.period.to)}</span></h2>
      <Table
        rows={rows}
        rowClass={(r) => r.kind}
        cols={detailed ? [
          { head: "Particulars", cell: (r) => r.name },
          { head: "Opening", cell: (r) => drcr(r.bal.opening), num: true, width: "150px" },
          { head: "Debit", cell: (r) => fmt(r.bal.debit, true), num: true, width: "140px" },
          { head: "Credit", cell: (r) => fmt(r.bal.credit, true), num: true, width: "140px" },
          { head: "Closing", cell: (r) => drcr(r.bal.closing), num: true, width: "150px" },
        ] : [
          { head: "Particulars", cell: (r) => r.name },
          { head: "Debit", cell: (r) => (r.bal.closing > 0 ? fmt(r.bal.closing) : ""), num: true, width: "160px" },
          { head: "Credit", cell: (r) => (r.bal.closing < 0 ? fmt(-r.bal.closing) : ""), num: true, width: "160px" },
        ]}
        onEnter={drill}
        foot={detailed
          ? ["Grand Total", drcr(sum((r) => r.bal.opening)), fmt(sum((r) => r.bal.debit)), fmt(sum((r) => r.bal.credit)), drcr(closing)]
          : ["Grand Total", fmt(sum((r) => Math.max(r.bal.closing, 0))), fmt(sum((r) => Math.max(-r.bal.closing, 0)))]}
      />
      {group === null && closing !== 0 && <div className="warn">Difference in opening balances: {drcr(closing)}</div>}
      <ReportHint more="Alt+F1 detailed/condensed" />
    </div>
  );
}
