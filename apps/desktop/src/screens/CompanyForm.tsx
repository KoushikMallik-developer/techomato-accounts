// Company creation / alteration (F11).
import { useEffect, useState } from "react";
import { api, errText, CompanyInfo } from "../api";
import { useApp } from "../context";
import { Field, useFormKeys } from "../components/Form";
import { parseDate, showDate, todayIso } from "../format";

function defaultFy(): string {
  const t = todayIso();
  const y = Number(t.slice(0, 4)) - (Number(t.slice(5, 7)) < 4 ? 1 : 0);
  return `${y}-04-01`;
}

const blank = (): CompanyInfo => ({
  name: "", mailing_name: "", address: "", state_code: "", country: "India", gstin: "", pan: "",
  email: "", phone: "", fy_start: defaultFy(), books_from: defaultFy(), currency: "INR",
});

export function CompanyForm({ mode, then }: { mode: "create" | "alter"; then?: () => void }) {
  const app = useApp();
  const [c, setC] = useState<CompanyInfo>(mode === "alter" && app.company ? app.company : blank());
  const [fy, setFy] = useState(showDate(c.fy_start));
  const [books, setBooks] = useState(showDate(c.books_from));
  const [states, setStates] = useState<[string, string][]>([]);
  useEffect(() => { api.gstStates().then(setStates); }, []);
  const set = (k: keyof CompanyInfo) => (e: { target: { value: string } }) => setC({ ...c, [k]: e.target.value });

  const save = async () => {
    const fy_start = parseDate(fy), books_from = parseDate(books);
    if (!fy_start || !books_from) return app.notify("Enter valid dates", "error");
    const info = { ...c, fy_start, books_from, gstin: c.gstin.trim().toUpperCase(), pan: c.pan.trim().toUpperCase() };
    try {
      if (mode === "create") {
        const created = await api.createCompany(info);
        await app.enterCompany(created, false);
        app.notify(`Company ${created.name} created`);
        then?.();
      } else {
        await api.updateCompany(info);
        app.setCompany(await api.companyInfo());
        app.notify("Company altered");
        app.pop();
      }
    } catch (e) {
      app.notify(errText(e), "error");
    }
  };
  useFormKeys(save);

  return (
    <div className="form" data-form>
      <h2 className="form-title">{mode === "create" ? "Company Creation" : "Company Alteration"}</h2>
      <Field label="Company name"><input autoFocus value={c.name} onChange={set("name")} /></Field>
      <Field label="Mailing name"><input value={c.mailing_name} onChange={set("mailing_name")} placeholder={c.name} /></Field>
      <Field label="Address"><input value={c.address} onChange={set("address")} /></Field>
      <Field label="State">
        <select value={c.state_code} onChange={set("state_code")}>
          <option value="">— Not applicable —</option>
          {states.map(([code, name]) => <option key={code} value={code}>{name} ({code})</option>)}
        </select>
      </Field>
      <Field label="Country"><input value={c.country} onChange={set("country")} /></Field>
      <Field label="GSTIN/UIN" hint="State is taken from the GSTIN"><input value={c.gstin} onChange={set("gstin")} maxLength={15} /></Field>
      <Field label="PAN"><input value={c.pan} onChange={set("pan")} maxLength={10} /></Field>
      <Field label="E-mail"><input value={c.email} onChange={set("email")} /></Field>
      <Field label="Phone"><input value={c.phone} onChange={set("phone")} /></Field>
      <Field label="Financial year beginning from" hint="e.g. 1-4-2025"><input value={fy} onChange={(e) => setFy(e.target.value)} /></Field>
      <Field label="Books beginning from"><input value={books} onChange={(e) => setBooks(e.target.value)} /></Field>
      <Field label="Base currency"><input value={c.currency} onChange={set("currency")} maxLength={3} /></Field>
      <p className="muted small">Enter moves to the next field · Ctrl+A accepts · Esc quits without saving</p>
    </div>
  );
}
