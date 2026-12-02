// Bill-wise outstanding receivables / payables with ageing, as at the period end.
import { useEffect, useMemo, useState } from "react";
import { api, errText, OutstandingRow } from "../api";
import { useApp, useActive } from "../context";
import { Menu } from "../components/Menu";
import { Table } from "../components/Table";
import { fmt, showDate } from "../format";
import { VoucherEntry } from "./VoucherEntry";
import { LedgerVouchers } from "./LedgerReport";
import { useReportKeys, ReportHint, csvAmt } from "../components/ReportKeys";

const BUCKETS = ["0-30", "31-60", "61-90", "91-180", "> 180"];

export function OutstandingMenu() {
  const app = useApp();
  return (
    <div className="split">
      <div className="panel info">
        <h2>Outstandings</h2>
        <p>Pending bills by party, as at the end of the current period, with ageing by bill date.</p>
        <p className="muted small">Unallocated amounts show as "On Account", so each party's total always equals its ledger balance.</p>
      </div>
      <Menu title="Outstandings" items={[
        { label: "Receivables", hotkey: "R", onSelect: () => app.push(<Outstanding receivables />, "Receivables") },
        { label: "Payables", hotkey: "P", onSelect: () => app.push(<Outstanding receivables={false} />, "Payables") },
      ]} />
    </div>
  );
}

type Party = { ledger_id: number; ledger: string; pending: number; overdue: number; buckets: number[] };

export function Outstanding({ receivables, overdueOnly, advancesOnly }: { receivables: boolean; overdueOnly?: boolean; advancesOnly?: boolean }) {
  const app = useApp();
  const active = useActive();
  const asOf = app.period.to;
  const [rows, setRows] = useState<OutstandingRow[]>([]);
  const [partyWise, setPartyWise] = useState(false);
  useEffect(() => { if (active) api.outstanding(receivables, asOf).then((r) => setRows(overdueOnly ? r.filter((x) => x.name && x.overdue_days > 0) : advancesOnly ? r.filter((x) => !x.name) : r)).catch((e) => app.notify(errText(e), "error")); }, [active, asOf, receivables]);

  const parties = useMemo(() => {
    const m = new Map<number, Party>();
    for (const r of rows) {
      const p = m.get(r.ledger_id) ?? { ledger_id: r.ledger_id, ledger: r.ledger, pending: 0, overdue: 0, buckets: BUCKETS.map(() => 0) };
      p.pending += r.pending;
      if (r.overdue_days > 0) p.overdue += r.pending;
      p.buckets[Math.max(0, BUCKETS.indexOf(r.bucket))] += r.name ? r.pending : 0;
      m.set(r.ledger_id, p);
    }
    return [...m.values()];
  }, [rows]);
  const total = rows.reduce((s, r) => s + r.pending, 0);
  const title = (overdueOnly ? "Overdue " : advancesOnly ? "Pending Advances: " : "") + (receivables ? "Bills Receivable" : "Bills Payable");
  useReportKeys(title, () => partyWise
    ? [["Party", "Pending", "Overdue", ...BUCKETS], ...parties.map((p) => [p.ledger, csvAmt(p.pending), csvAmt(p.overdue), ...p.buckets.map(csvAmt)])]
    : [["Date", "Ref", "Party", "Pending", "Due on", "Overdue days", "Age"], ...rows.map((r) => [r.date, r.name || "On Account", r.ledger, csvAmt(r.pending), r.due_date ?? "", r.overdue_days, r.bucket])],
    { "Alt+F1": () => setPartyWise((p) => !p) });

  return (
    <div className="report">
      <h2 className="report-title">{title} <span className="muted">as at {showDate(asOf)} · {partyWise ? "party-wise" : "bill-wise"}</span></h2>
      {partyWise ? (
        <Table<Party>
          rows={parties}
          cols={[
            { head: "Party", cell: (p) => p.ledger },
            { head: "Pending", cell: (p) => fmt(p.pending), num: true },
            { head: "Overdue", cell: (p) => fmt(p.overdue, true), num: true },
            ...BUCKETS.map((b, i) => ({ head: `${b} days`, cell: (p: Party) => fmt(p.buckets[i], true), num: true })),
          ]}
          onEnter={(p) => app.push(<LedgerVouchers ledgerId={p.ledger_id} />, p.ledger)}
          foot={["Total", fmt(total), fmt(parties.reduce((s, p) => s + p.overdue, 0)), ...BUCKETS.map((_, i) => fmt(parties.reduce((s, p) => s + p.buckets[i], 0)))]}
        />
      ) : (
        <Table<OutstandingRow>
          rows={rows}
          rowClass={(r) => (r.overdue_days > 0 && r.name ? "overdue" : "")}
          cols={[
            { head: "Date", cell: (r) => (r.date ? showDate(r.date) : ""), width: "110px" },
            { head: "Ref. No.", cell: (r) => r.name || <i>On Account</i>, width: "130px" },
            { head: "Party", cell: (r) => r.ledger },
            { head: "Pending", cell: (r) => fmt(r.pending), num: true, width: "140px" },
            { head: "Due on", cell: (r) => (r.due_date ? showDate(r.due_date) : ""), width: "110px" },
            { head: "Overdue by", cell: (r) => (r.overdue_days && r.name ? `${r.overdue_days} days` : ""), num: true, width: "100px" },
          ]}
          onEnter={(r) => r.voucher_id
            ? app.push(<VoucherEntry typeId={0} voucherId={r.voucher_id} />, "Voucher Alteration")
            : app.push(<LedgerVouchers ledgerId={r.ledger_id} />, r.ledger)}
          foot={["", "", "Total", fmt(total), "", ""]}
        />
      )}
      <ReportHint more="Alt+F1 bill-wise/party-wise · negative = advance / excess" />
    </div>
  );
}
