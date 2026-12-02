// Bill-wise details for one voucher line. Opens with a suggestion from the Rust engine
// (oldest pending bills first, remainder On Account); the user can change any row.
import { useEffect, useState } from "react";
import { api, errText, Allocation, OpenBill, RefType } from "../api";
import { useApp } from "../context";
import { formEnter } from "../components/Form";
import { drcr, fmt, parseDate, parsePaise, showDate } from "../format";
import { SHORTCUTS, useKeys } from "../keyboard";
import { useActive } from "../context";

const TYPES: [RefType, string][] = [["New", "New Ref"], ["Agst", "Agst Ref"], ["Advance", "Advance"], ["OnAccount", "On Account"]];

interface Row { ref_type: RefType; name: string; due: string; amount: string }

interface Props {
  ledgerId: number;
  ledgerName: string;
  /** Signed line amount in paise (+ Dr / - Cr). */
  amount: number;
  date: string;
  voucherId: number | null;
  voucherNumber: string;
  initial: Allocation[] | null;
  /** True when the line raises a bill: a debit to a customer or a credit to a supplier. */
  raisesBill: boolean;
  onDone(allocations: Allocation[]): void;
}

export function BillWise({ ledgerId, ledgerName, amount, date, voucherId, voucherNumber, initial, raisesBill, onDone }: Props) {
  const app = useApp();
  const active = useActive();
  const sign = Math.sign(amount) || 1;
  const [pending, setPending] = useState<OpenBill[]>([]);
  const [rows, setRows] = useState<Row[] | null>(null);
  const toRow = (a: Allocation): Row => ({ ref_type: a.ref_type, name: a.name, due: a.due_date ? showDate(a.due_date) : "", amount: fmt(a.amount * sign) });

  useEffect(() => {
    api.pendingBills(ledgerId, date, voucherId).then(setPending).catch((e) => app.notify(errText(e), "error"));
    if (initial?.length) setRows(initial.map(toRow));
    else api.suggestBills(ledgerId, amount, date, voucherId).then((s) => {
      // Nothing to settle and the line raises a bill (e.g. a sale in a journal): suggest New Ref.
      if (raisesBill && s.length === 1 && s[0].ref_type === "OnAccount") setRows([{ ref_type: "New", name: voucherNumber, due: "", amount: fmt(Math.abs(amount)) }]);
      else setRows(s.map(toRow));
    }).catch((e) => { app.notify(errText(e), "error"); setRows([{ ref_type: "OnAccount", name: "", due: "", amount: fmt(Math.abs(amount)) }]); });
  }, []);

  const total = (rows ?? []).reduce((s, r) => s + (parsePaise(r.amount) ?? 0), 0) * sign;
  const remaining = amount - total;
  const set = (i: number, patch: Partial<Row>) => setRows((rs) => rs!.map((r, j) => (j === i ? { ...r, ...patch } : r)));

  const toAllocations = (): Allocation[] | string => {
    const out: Allocation[] = [];
    for (const r of rows ?? []) {
      const p = parsePaise(r.amount);
      if (p === null) return "Invalid amount";
      if (p === 0) continue;
      let due: string | null = null;
      if (r.due.trim()) {
        due = parseDate(r.due, date);
        if (!due) return `Invalid due date '${r.due}'`;
      }
      if (r.ref_type !== "OnAccount" && !r.name.trim()) return "Each bill needs a reference name";
      out.push({ ref_type: r.ref_type, name: r.ref_type === "OnAccount" ? "" : r.name.trim(), amount: p * sign, due_date: due });
    }
    return out;
  };

  const accept = () => {
    const a = toAllocations();
    if (typeof a === "string") return app.notify(a, "error");
    if (a.reduce((s, x) => s + x.amount, 0) !== amount) return app.notify(`Bill-wise total must equal ${drcr(amount)}`, "error");
    onDone(a);
    app.pop();
  };

  useKeys({
    Enter: (e) => {
      const t = e.target as HTMLElement;
      // Enter on the last amount: add a row for any remainder, or accept when balanced.
      if (t.dataset.last === "1") {
        if (remaining === 0) return accept();
        setRows((rs) => [...rs!, { ref_type: pending.some((b) => b.name) ? "Agst" : "OnAccount", name: "", due: "", amount: fmt(Math.abs(remaining)) }]);
        setTimeout(() => document.querySelector<HTMLSelectElement>("[data-billrow='last'] select")?.focus(), 0);
        return;
      }
      return formEnter(e, accept);
    },
    [SHORTCUTS.accept]: () => accept(),
    "Alt+D": (e) => {
      const i = Number((e.target as HTMLElement).closest("tr")?.dataset.index);
      if (Number.isInteger(i) && rows && rows.length > 1) setRows(rows.filter((_, j) => j !== i));
    },
  }, active);

  if (!rows) return <div className="pad muted">Loading bills…</div>;
  return (
    <div className="voucher" data-form>
      <div className="v-head">
        <span className="v-type">Bill-wise Details</span>
        <span>for <b>{ledgerName}</b></span>
        <span className="v-date">Up to <b>{drcr(amount)}</b></span>
      </div>
      <div className="bill-split">
        <table className="v-lines">
          <thead><tr><th>Type of ref</th><th>Name</th><th>Due date</th><th className="num">Amount</th></tr></thead>
          <tbody>
            {rows.map((r, i) => (
              <tr key={i} data-index={i} data-billrow={i === rows.length - 1 ? "last" : ""}>
                <td>
                  <select autoFocus={i === 0} value={r.ref_type} onChange={(e) => set(i, { ref_type: e.target.value as RefType })}>
                    {TYPES.map(([v, label]) => <option key={v} value={v}>{label}</option>)}
                  </select>
                </td>
                <td><input value={r.name} list="pending-bills" disabled={r.ref_type === "OnAccount"} onChange={(e) => set(i, { name: e.target.value })} /></td>
                <td><input value={r.due} disabled={r.ref_type === "OnAccount" || r.ref_type === "Agst"} placeholder="optional" onChange={(e) => set(i, { due: e.target.value })} /></td>
                <td><input className="num" data-last={i === rows.length - 1 ? "1" : "0"} value={r.amount} onChange={(e) => set(i, { amount: e.target.value })} /></td>
              </tr>
            ))}
          </tbody>
          <tfoot>
            <tr className={remaining ? "unbalanced" : ""}>
              <td colSpan={3}>Total{remaining !== 0 && <span className="warn-inline"> — {drcr(remaining)} not allocated</span>}</td>
              <td className="num">{drcr(total)}</td>
            </tr>
          </tfoot>
        </table>
        <datalist id="pending-bills">{pending.filter((b) => b.name).map((b) => <option key={b.name} value={b.name}>{drcr(b.pending)}</option>)}</datalist>
        <div className="bill-pending">
          <div className="picker-title">Pending bills</div>
          {pending.length === 0 && <div className="pad muted small">No pending bills</div>}
          {pending.map((b) => (
            <div key={b.name || "on-account"} className="kv small">
              <span>{b.name || "On Account"} {b.date && <span className="muted">· {showDate(b.date)}</span>}</span>
              <b>{drcr(b.pending)}</b>
            </div>
          ))}
        </div>
      </div>
      <p className="muted small">Enter next field · Enter on the last amount adds a row for the remainder or accepts · Alt+D remove row · Ctrl+A accept · Esc cancel</p>
    </div>
  );
}
