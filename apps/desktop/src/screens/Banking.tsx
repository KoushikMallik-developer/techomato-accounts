// Banking: bank reconciliation (with statement CSV matching), cheque register, books lock.
import { useEffect, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { api, errText, BankBook, BankInstrument, Cheque } from "../api";
import { useApp, useActive } from "../context";
import { SubMenu } from "../components/SubMenu";
import { Table } from "../components/Table";
import { Picker } from "../components/Picker";
import { Field, useFormKeys } from "../components/Form";
import { fmt, parseDate, parsePaise, showDate } from "../format";
import { useKeys, SHORTCUTS } from "../keyboard";
import { ReportHint } from "../components/ReportKeys";

export function BankingMenu() {
  const app = useApp();
  return (
    <SubMenu title="Banking" items={[
      { label: "Reconciliation", heading: true },
      { label: "Banking Activities (Reconciliation)", hotkey: "R", onSelect: () => app.push(<BankPick next="recon" />, "Bank Reconciliation") },
      { label: "Cheque", heading: true },
      { label: "Cheque Register", hotkey: "C", onSelect: () => app.push(<BankPick next="cheques" />, "Cheque Register") },
      { label: "Instruments", heading: true },
      { label: "Post-dated Summary", hotkey: "P", onSelect: () => app.push(<InstrumentReport kind="post-dated" title="Post-dated Summary" />, "Post-dated Summary") },
      { label: "Deposit Slip (receipts)", hotkey: "D", onSelect: () => app.push(<InstrumentReport kind="deposit" title="Deposit Slip" />, "Deposit Slip") },
      { label: "Payment Advice (payments)", hotkey: "A", onSelect: () => app.push(<InstrumentReport kind="payment" title="Payment Advice" />, "Payment Advice") },
      { label: "Other", heading: true },
      { label: "Lock Books (period lock)", hotkey: "L", disabled: !app.can("ManageCompany"), onSelect: () => app.push(<LockBooks />, "Lock Books") },
      { label: "", gap: true },
      { label: "Quit", hotkey: "Q", onSelect: () => app.pop() },
    ]} />
  );
}

function BankPick({ next }: { next: "recon" | "cheques" }) {
  const app = useApp();
  const [banks, setBanks] = useState<[number, string][]>([]);
  useEffect(() => { api.bankLedgers().then(setBanks).catch((e) => app.notify(errText(e), "error")); }, []);
  return (
    <div className="form narrow" data-form>
      <Field label="Bank ledger" hint={banks.length ? "" : "Create a ledger under Bank Accounts first"}>
        <Picker autoFocus title="List of Bank Ledgers" value={null} options={banks.map(([id, name]) => ({ id, name }))}
          onChange={(id) => id && app.push(next === "recon" ? <Reconciliation ledgerId={id} /> : <ChequeRegister ledgerId={id} />, banks.find((b) => b[0] === id)?.[1] ?? "Bank")} />
      </Field>
    </div>
  );
}

function Reconciliation({ ledgerId }: { ledgerId: number }) {
  const app = useApp();
  const active = useActive();
  const [book, setBook] = useState<BankBook | null>(null);
  const load = () => api.bankBook(ledgerId, app.period.from, app.period.to).then(setBook).catch((e) => app.notify(errText(e), "error"));
  useEffect(() => { if (active) load(); }, [active]);
  const toggle = async (r: BankBook["rows"][number]) => {
    try { await api.setBankDate(r.voucher_id, ledgerId, r.bank_date ? null : r.date); await load(); } catch (e) { app.notify(errText(e), "error"); }
  };
  const importStatement = async () => {
    const f = await open({ multiple: false, filters: [{ name: "Bank statement CSV", extensions: ["csv"] }] });
    if (!f || Array.isArray(f)) return;
    try {
      const m = await api.matchStatement(ledgerId, f, 3);
      const hits = m.filter((x) => x.voucher_id);
      if (!hits.length) return app.notify(`No matches among ${m.length} statement lines`, "error");
      if (!(await app.confirm(`${hits.length} of ${m.length} statement lines match book entries. Mark them reconciled on the statement dates?`))) return;
      for (const h of hits) await api.setBankDate(h.voucher_id!, ledgerId, h.line.date);
      app.notify(`${hits.length} entries reconciled; ${m.length - hits.length} statement lines unmatched`);
      await load();
    } catch (e) { app.notify(errText(e), "error"); }
  };
  if (!book) return <div className="pad">Loading…</div>;
  return (
    <div className="report">
      <h2 className="report-title">Bank Reconciliation <span className="muted">{showDate(app.period.from)} to {showDate(app.period.to)}</span></h2>
      <Table rows={book.rows} cols={[
        { head: "Date", cell: (r) => showDate(r.date), width: "100px" },
        { head: "Particulars", cell: (r) => r.particulars },
        { head: "Vch", cell: (r) => `${r.voucher_type} ${r.number}`, width: "150px" },
        { head: "Deposit", cell: (r) => (r.amount > 0 ? fmt(r.amount) : ""), num: true, width: "120px" },
        { head: "Payment", cell: (r) => (r.amount < 0 ? fmt(-r.amount) : ""), num: true, width: "120px" },
        { head: "Bank date", cell: (r) => (r.bank_date ? showDate(r.bank_date) : ""), width: "100px" },
      ]} onEnter={toggle} empty="No entries on this bank ledger in the period" />
      <table className="grid compact"><tbody>
        <tr><td>Balance as per books</td><td className="num">{fmt(book.balance_books)}</td></tr>
        <tr><td>Less: deposits not yet in bank</td><td className="num">{fmt(book.uncleared_deposits)}</td></tr>
        <tr><td>Add: payments not yet presented</td><td className="num">{fmt(book.uncleared_payments)}</td></tr>
        <tr><td><b>Balance as per bank</b></td><td className="num"><b>{fmt(book.balance_bank)}</b></td></tr>
      </tbody></table>
      <p className="muted small">Enter marks/unmarks the entry as cleared on its voucher date · <button onClick={importStatement}>Import statement CSV</button> (Debit/Credit or Amount columns; Excel files: save as CSV first). Esc back.</p>
      <ReportHint more="Enter toggle cleared" />
    </div>
  );
}

function ChequePrint({ c }: { c: Cheque }) {
  const app = useApp();
  const active = useActive();
  const [words, setWords] = useState("");
  useEffect(() => { api.amountWords(c.amount).then(setWords).catch((e) => app.notify(errText(e), "error")); }, []);
  useKeys({ [SHORTCUTS.print]: () => window.print() }, active);
  if (c.kind !== "Issued") return <div className="pad">Only issued cheques can be printed. Esc back.</div>;
  const d = c.date.split("-").reverse().join(""); // DDMMYYYY
  return (
    <div className="invoice-wrap">
      <style>{`@media print { @page { size: 203mm 90mm; margin: 0; } }`}</style>
      <p className="muted small noprint">Load the cheque leaf, then Ctrl+P. Positions follow a generic layout; test on a plain sheet first. Esc back</p>
      <div className="cheque">
        <div className="chq-cross">A/C PAYEE</div>
        <div className="chq-date">{d}</div>
        <div className="chq-payee">{c.party || "—"}</div>
        <div className="chq-words">{words.replace(/^Rupees\s*/, "")}</div>
        <div className="chq-amount">₹ {fmt(c.amount)}</div>
        <div className="chq-sign">{app.company?.name}</div>
      </div>
    </div>
  );
}

function ChequeRegister({ ledgerId }: { ledgerId: number }) {
  const app = useApp();
  const active = useActive();
  const [rows, setRows] = useState<Cheque[]>([]);
  const load = () => api.cheques(ledgerId).then(setRows).catch((e) => app.notify(errText(e), "error"));
  useEffect(() => { if (active) load(); }, [active]);
  const setStatus = async (c: Cheque, status: Cheque["status"]) => {
    try { await api.saveCheque({ ...c, status }); await load(); } catch (e) { app.notify(errText(e), "error"); }
  };
  const today = new Date().toISOString().slice(0, 10);
  return (
    <div className="report">
      <h2 className="report-title">Cheque Register <span className="muted">{rows.length} cheques</span></h2>
      <Table rows={rows} rowClass={(c) => (c.status === "Pending" && c.date > today ? "muted" : "")} cols={[
        { head: "Date", cell: (c) => showDate(c.date), width: "100px" },
        { head: "Cheque no.", cell: (c) => c.number, width: "120px" },
        { head: "Type", cell: (c) => c.kind, width: "90px" },
        { head: "Party", cell: (c) => c.party },
        { head: "Amount", cell: (c) => fmt(c.amount), num: true, width: "120px" },
        { head: "Status", cell: (c) => (c.status === "Pending" && c.date > today ? "Post-dated" : c.status), width: "110px" },
      ]}
        extraKeys={(c) => ({
          "Alt+C": () => app.push(<ChequeForm ledgerId={ledgerId} />, "Cheque Entry"),
          "Alt+L": () => { if (c) setStatus(c, "Cleared"); },
          "Alt+B": () => { if (c) setStatus(c, "Bounced"); },
          "Alt+X": () => { if (c) setStatus(c, "Cancelled"); },
          "Alt+P": () => { if (c) app.push(<ChequePrint c={c} />, "Cheque Print"); },
        })}
        empty="No cheques — press Alt+C to register one" />
      <ReportHint more="Alt+C add · Alt+L cleared · Alt+B bounced · Alt+X cancelled · Alt+P print" />
    </div>
  );
}

function ChequeForm({ ledgerId }: { ledgerId: number }) {
  const app = useApp();
  const [kind, setKind] = useState<Cheque["kind"]>("Issued");
  const [number, setNumber] = useState("");
  const [date, setDate] = useState(showDate(app.vDate));
  const [amount, setAmount] = useState("");
  const [party, setParty] = useState("");
  const save = async () => {
    const d = parseDate(date), a = parsePaise(amount);
    if (!d || !a || a <= 0) return app.notify("Check date and amount", "error");
    try {
      await api.saveCheque({ id: null, ledger_id: ledgerId, kind, number, date: d, amount: a, party, status: "Pending", voucher_id: null });
      app.pop();
    } catch (e) { app.notify(errText(e), "error"); }
  };
  useFormKeys(save);
  return (
    <div className="form narrow" data-form>
      <h2 className="form-title">Cheque Entry</h2>
      <Field label="Type"><select autoFocus value={kind} onChange={(e) => setKind(e.target.value as Cheque["kind"])}><option>Issued</option><option>Received</option></select></Field>
      <Field label="Cheque number"><input value={number} onChange={(e) => setNumber(e.target.value)} /></Field>
      <Field label="Cheque date" hint="A future date makes it post-dated"><input value={date} onChange={(e) => setDate(e.target.value)} /></Field>
      <Field label="Amount"><input className="num" value={amount} onChange={(e) => setAmount(e.target.value)} /></Field>
      <Field label="Party"><input value={party} onChange={(e) => setParty(e.target.value)} /></Field>
      <p className="muted small">Ctrl+A accept · Esc quit</p>
    </div>
  );
}

function LockBooks() {
  const app = useApp();
  const [d, setD] = useState("");
  useEffect(() => { api.lockDate().then((x) => setD(x ? showDate(x) : "")); }, []);
  const save = async () => {
    const iso = d.trim() ? parseDate(d) : null;
    if (d.trim() && !iso) return app.notify("Invalid date", "error");
    try { await api.setLockDate(iso); app.notify(iso ? `Books locked up to ${showDate(iso)}` : "Books unlocked"); app.pop(); } catch (e) { app.notify(errText(e), "error"); }
  };
  useFormKeys(save);
  return (
    <div className="form narrow" data-form>
      <h2 className="form-title">Lock Books</h2>
      <Field label="Lock entries up to" hint="Leave empty to unlock. Used after year-end or GST filing."><input autoFocus value={d} onChange={(e) => setD(e.target.value)} /></Field>
      <p className="muted small">Ctrl+A accept · Esc quit. Locked entries can't be created, altered or cancelled.</p>
    </div>
  );
}

/** Bank vouchers by instrument: post-dated cheques, deposit slip (receipts) and payment advice (payments). */
function InstrumentReport({ kind, title }: { kind: string; title: string }) {
  const app = useApp();
  const active = useActive();
  const [rows, setRows] = useState<BankInstrument[]>([]);
  useEffect(() => {
    if (active) api.bankInstruments(kind, app.period.from, app.period.to).then(setRows).catch((e) => app.notify(errText(e), "error"));
  }, [active, app.period]);
  return (
    <div className="report">
      <h2 className="report-title">{title} <span className="muted">{showDate(app.period.from)} to {showDate(app.period.to)}</span></h2>
      <Table rows={rows} empty="No bank vouchers with instrument details in this period" cols={[
        { head: "Inst. Date", cell: (r) => showDate(r.inst_date ?? r.date), width: "110px" },
        { head: "Particulars", cell: (r) => r.particulars },
        { head: "Vch Type", cell: (r) => r.voucher_type, width: "110px" },
        { head: "Vch No.", cell: (r) => r.number, width: "80px" },
        { head: "Type", cell: (r) => r.txn_type, width: "120px" },
        { head: "Inst. No.", cell: (r) => r.inst_no, width: "100px" },
        { head: "Bank", cell: (r) => r.bank_name, width: "140px" },
        { head: "Amount", cell: (r) => fmt(r.amount), num: true, width: "130px" },
      ]} foot={["", `${rows.length} instruments`, "", "", "", "", "", fmt(rows.reduce((s, r) => s + r.amount, 0))]} />
      <ReportHint />
    </div>
  );
}
