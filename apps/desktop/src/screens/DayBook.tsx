// Day Book / voucher register. Enter alters, Alt+X cancels the selected voucher.
import { useEffect, useState } from "react";
import { api, errText, DayBookRow } from "../api";
import { useApp, useActive } from "../context";
import { Table } from "../components/Table";
import { fmt, showDate } from "../format";
import { VoucherEntry } from "./VoucherEntry";
import { useReportKeys, ReportHint, csvAmt } from "../components/ReportKeys";
import { SHORTCUTS } from "../keyboard";

/** Tally shows the particulars ledger on the side it was entered: receipts, purchases and credit notes credit it. */
const isCredit = (r: DayBookRow) => /^(receipt|purchase|credit note)/i.test(r.voucher_type);

/** `range` overrides the period (register month drill); `base` / `only` narrow the rows for registers and exception lists. */
export function DayBook({ voucherType, title = "Day Book", range, base, only, ids }: { voucherType?: number; title?: string; range?: { from: string; to: string }; base?: string; only?: (r: DayBookRow) => boolean; ids?: number[] }) {
  const app = useApp();
  const active = useActive();
  const [rows, setRows] = useState<DayBookRow[]>([]);
  const from = range?.from ?? app.period.from, to = range?.to ?? app.period.to;
  const load = () => api.dayBook(from, to, voucherType ?? null).then((r) => setRows(r.filter((x) => (!base || x.base_type === base) && (!only || only(x)) && (!ids || ids.includes(x.id))))).catch((e) => app.notify(errText(e), "error"));
  useEffect(() => { if (active) load(); }, [active, app.period, range?.from, range?.to, ids]);
  useReportKeys(title, () => [["Date", "Particulars", "Voucher Type", "Vch No.", "Amount", "Status", "Narration"],
    ...rows.map((r) => [r.date, r.particulars, r.voucher_type, r.number, csvAmt(r.amount), r.cancelled ? "Cancelled" : "", r.narration])]);

  const cancel = async (r?: DayBookRow) => {
    if (!r || r.cancelled) return;
    const reason = await app.prompt(`Cancel ${r.voucher_type} ${r.number}? Reason:`, "");
    if (reason === null) return;
    try { await api.cancelVoucher(r.id, reason); app.notify("Voucher cancelled"); load(); } catch (e) { app.notify(errText(e), "error"); }
  };

  return (
    <div className="report">
      <h2 className="report-title">{title} <span className="muted">{showDate(from)} to {showDate(to)}</span></h2>
      <Table
        rows={rows}
        rowClass={(r) => (r.cancelled ? "cancelled" : "")}
        cols={[
          { head: "Date", cell: (r) => showDate(r.date), width: "110px" },
          { head: "Particulars", cell: (r) => <>{r.particulars}{r.narration && <div className="muted small">{r.narration}</div>}</> },
          { head: "Vch Type", cell: (r) => r.voucher_type, width: "120px" },
          { head: "Vch No.", cell: (r) => r.number, width: "90px" },
          { head: "Debit Amount", cell: (r) => (r.cancelled ? "(cancelled)" : isCredit(r) ? "" : fmt(r.amount)), num: true, width: "130px" },
          { head: "Credit Amount", cell: (r) => (!r.cancelled && isCredit(r) ? fmt(r.amount) : ""), num: true, width: "130px" },
        ]}
        onEnter={(r) => app.push(<VoucherEntry typeId={0} voucherId={r.id} />, "Voucher Alteration")}
        extraKeys={(r) => ({
          [SHORTCUTS.cancelVoucher]: () => { cancel(r); },
          "2": () => { if (r && app.can("VoucherCreate")) app.push(<VoucherEntry typeId={0} copyFrom={r.id} />, "Voucher Creation"); },
          I: () => { if (r && app.can("VoucherCreate")) app.push(<VoucherEntry typeId={app.vtypes.find((v) => v.name === "Payment")?.id ?? app.vtypes[0].id} onDate={r.date} />, "Voucher Creation"); },
          D: () => { cancel(r); },
          A: () => { const t = app.vtypes.find((v) => v.name === "Payment") ?? app.vtypes[0]; if (t && app.can("VoucherCreate")) app.push(<VoucherEntry typeId={t.id} />, "Voucher Creation"); },
        })}
        foot={["", `${rows.filter((r) => !r.cancelled).length} vouchers`, "", "", "", ""]}
      />
      <ReportHint more="A add voucher · I insert (new voucher on the selected date) · 2 duplicate · D cancel (books keep a trail, nothing is erased) · Alt+X cancel voucher" />
    </div>
  );
}
