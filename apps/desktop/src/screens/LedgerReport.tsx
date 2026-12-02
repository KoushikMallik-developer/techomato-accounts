// Ledger selection and ledger account (vouchers with opening/closing).
import { useEffect, useState } from "react";
import { api, errText, LedgerReport } from "../api";
import { useApp, useActive } from "../context";
import { Table } from "../components/Table";
import { Picker } from "../components/Picker";
import { Field } from "../components/Form";
import { drcr, fmt, showDate } from "../format";
import { VoucherEntry } from "./VoucherEntry";
import { useReportKeys, ReportHint, csvAmt } from "../components/ReportKeys";

export function LedgerSelect() {
  const app = useApp();
  return (
    <div className="form narrow" data-form>
      <Field label="Name of Ledger">
        <Picker autoFocus title="List of Ledgers" value={null}
          options={app.ledgers.map((l) => ({ id: l.id, name: l.name, hint: l.group_name }))}
          onChange={(id) => id && app.push(<LedgerVouchers ledgerId={id} />, app.ledgers.find((l) => l.id === id)?.name ?? "Ledger")} />
      </Field>
    </div>
  );
}

export function LedgerVouchers({ ledgerId }: { ledgerId: number }) {
  const app = useApp();
  const active = useActive();
  const [r, setR] = useState<LedgerReport | null>(null);
  useEffect(() => {
    if (active) api.ledgerReport(ledgerId, app.period.from, app.period.to).then(setR).catch((e) => app.notify(errText(e), "error"));
  }, [active, app.period, ledgerId]);
  useReportKeys(`Ledger ${r?.ledger ?? ""}`, () => [["Date", "Particulars", "Vch Type", "Vch No.", "Debit", "Credit"],
    ["", "Opening Balance", "", "", csvAmt(Math.max(r?.opening ?? 0, 0)), csvAmt(Math.max(-(r?.opening ?? 0), 0))],
    ...(r?.rows ?? []).map((x) => [x.date, x.particulars, x.voucher_type, x.number, csvAmt(x.debit), csvAmt(x.credit)]),
    ["", "Closing Balance", "", "", csvAmt(Math.max(r?.closing ?? 0, 0)), csvAmt(Math.max(-(r?.closing ?? 0), 0))]]);
  if (!r) return <div className="pad muted">Loading…</div>;
  return (
    <div className="report">
      <h2 className="report-title">Ledger: {r.ledger} <span className="muted">{showDate(app.period.from)} to {showDate(app.period.to)}</span></h2>
      <div className="kv-line">Opening balance <b>{drcr(r.opening) || "Nil"}</b></div>
      <Table
        rows={r.rows}
        cols={[
          { head: "Date", cell: (x) => showDate(x.date), width: "110px" },
          { head: "Particulars", cell: (x) => x.particulars },
          { head: "Vch Type", cell: (x) => x.voucher_type, width: "120px" },
          { head: "Vch No.", cell: (x) => x.number, width: "90px" },
          { head: "Debit", cell: (x) => fmt(x.debit, true), num: true, width: "140px" },
          { head: "Credit", cell: (x) => fmt(x.credit, true), num: true, width: "140px" },
        ]}
        onEnter={(x) => app.push(<VoucherEntry typeId={0} voucherId={x.voucher_id} />, "Voucher Alteration")}
        foot={["", "Current total", "", "", fmt(r.total_debit), fmt(r.total_credit)]}
      />
      <div className="kv-line">Closing balance <b>{drcr(r.closing) || "Nil"}</b></div>
      <ReportHint />
    </div>
  );
}
