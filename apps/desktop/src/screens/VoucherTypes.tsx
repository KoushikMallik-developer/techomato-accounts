// Voucher Type master (Tally: Create/Alter > Voucher Type) and the F10 "Other Vouchers" chooser.
import { useState } from "react";
import { api, errText, VoucherType } from "../api";
import { useApp } from "../context";
import { Field, useFormKeys } from "../components/Form";
import { Picker } from "../components/Picker";
import { VoucherEntry } from "./VoucherEntry";

const BASES = ["Contra", "Payment", "Receipt", "Journal", "Sales", "Purchase", "Credit Note", "Debit Note", "Memorandum", "Stock Journal"];

export function VoucherTypeForm({ id }: { id?: number }) {
  const app = useApp();
  const t = app.vtypes.find((v) => v.id === id);
  const reserved = !!t && BASES.includes(t.name) && t.name === t.base_type;
  const [name, setName] = useState(t?.name ?? "");
  const [base, setBase] = useState<number | null>(t ? BASES.indexOf(t.base_type) + 1 : null);
  const [prefix, setPrefix] = useState(t?.prefix ?? "");
  const [suffix, setSuffix] = useState(t?.suffix ?? "");
  const [next, setNext] = useState(String(t?.next_number ?? 1));
  const save = async () => {
    const n = Number(next);
    if (!base) return app.notify("Select the type of voucher", "error");
    if (!Number.isInteger(n) || n < 1) return app.notify("Next number must be a whole number, 1 or more", "error");
    try {
      await api.saveVoucherType(id ?? null, name, BASES[base - 1], prefix, suffix, n);
      await app.reload();
      app.notify(`Voucher type ${name} saved`);
      app.pop();
    } catch (e) { app.notify(errText(e), "error"); }
  };
  useFormKeys(save);
  return (
    <div className="form" data-form>
      <h2 className="form-title">{id ? "Voucher Type Alteration" : "Voucher Type Creation"}</h2>
      <Field label="Name"><input autoFocus value={name} disabled={reserved} onChange={(e) => setName(e.target.value)} /></Field>
      <h3>General</h3>
      <Field label="Select type of voucher">
        <Picker title="Types of Vouchers" value={base} onChange={setBase} options={BASES.map((b, i) => ({ id: i + 1, name: b }))} />
      </Field>
      <Field label="Number prefix"><input value={prefix} maxLength={10} onChange={(e) => setPrefix(e.target.value)} /></Field>
      <Field label="Number suffix"><input value={suffix} maxLength={10} onChange={(e) => setSuffix(e.target.value)} /></Field>
      <Field label="Next voucher number"><input className="num" value={next} onChange={(e) => setNext(e.target.value)} /></Field>
      <p className="muted small">Ctrl+A accept · Esc quit</p>
    </div>
  );
}

/** Pick a voucher type: to alter its master, or (entry) to start a voucher of that type. */
export function VoucherTypeList({ mode }: { mode: "alter" | "entry" }) {
  const app = useApp();
  return (
    <div className="form narrow" data-form>
      <Field label="Type of voucher">
        <Picker autoFocus title={mode === "entry" ? "Other Vouchers" : "List of Voucher Types"} value={null}
          options={app.vtypes.map((v: VoucherType) => ({ id: v.id, name: v.name, hint: v.base_type === v.name ? "" : v.base_type }))}
          onChange={(id) => id && (mode === "entry"
            ? app.push(<VoucherEntry typeId={id} />, "Voucher Creation")
            : app.push(<VoucherTypeForm id={id} />, "Voucher Type Alteration"))} />
      </Field>
    </div>
  );
}
