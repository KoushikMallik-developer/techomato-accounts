// Accounting masters: group and ledger creation/alteration.
import { useEffect, useMemo, useState } from "react";
import { api, errText, Group, LedgerInput, TaxNature } from "../api";
import { useApp, useActive } from "../context";
import { VoucherTypeForm, VoucherTypeList } from "./VoucherTypes";
import { SubMenu } from "../components/SubMenu";
import { Picker } from "../components/Picker";
import { Field, useFormKeys } from "../components/Form";
import { fmt, parsePaise } from "../format";
import { useKeys } from "../keyboard";
import { invForm, InvMasterList, InvKind, INV_TITLES } from "./InventoryMasters";
import { GstRateForm, GstRateList } from "./GstRateMaster";
import { CostCentreForm, CostCentreAlter, CurrencyForm, CurrencyAlter } from "./CostCurrency";

/** Is `groupId` equal to or under any group named in `roots`? */
export function isUnder(groups: Group[], groupId: number, roots: string[]): boolean {
  let g = groups.find((x) => x.id === groupId);
  for (let guard = 0; g && guard < 100; guard++) {
    if (roots.includes(g.name)) return true;
    g = groups.find((x) => x.id === g!.parent_id);
  }
  return false;
}

export function MastersMenu({ mode }: { mode: "create" | "alter" }) {
  const app = useApp();
  return (
    <SubMenu title={mode === "create" ? "Master Creation" : "Master Alteration"} items={[
        { label: "Accounting Masters", heading: true },
        { label: "Group", hotkey: "G", onSelect: () => app.push(mode === "create" ? <GroupForm /> : <MasterList kind="group" />, mode === "create" ? "Group Creation" : "Select Group") },
        { label: "Ledger", hotkey: "L", onSelect: () => app.push(mode === "create" ? <LedgerForm /> : <MasterList kind="ledger" />, mode === "create" ? "Ledger Creation" : "Select Ledger") },
        { label: "Cost Centre", hotkey: "E", onSelect: () => app.push(mode === "create" ? <CostCentreForm /> : <CostCentreAlter />, mode === "create" ? "Cost Centre Creation" : "Select Cost Centre") },
        { label: "Currency (and exchange rates)", hotkey: "Y", onSelect: () => app.push(mode === "create" ? <CurrencyForm /> : <CurrencyAlter />, mode === "create" ? "Currency Creation" : "Select Currency") },
        { label: "Voucher Type", hotkey: "V", onSelect: () => app.push(mode === "create" ? <VoucherTypeForm /> : <VoucherTypeList mode="alter" />, mode === "create" ? "Voucher Type Creation" : "Select Voucher Type") },
        { label: "Statutory", heading: true },
        { label: "GST Rate (HSN/SAC)", hotkey: "T", onSelect: () => app.push(mode === "create" ? <GstRateForm /> : <GstRateList />, mode === "create" ? "GST Rate Creation" : "GST Rates") },
        { label: "Inventory Masters", heading: true },
        ...(([["stockGroup", "R"], ["stockItem", "I"], ["unit", "U"], ["godown", "O"]] as [InvKind, string][]).map(([k, hk]) => ({
          label: INV_TITLES[k], hotkey: hk,
          onSelect: () => app.push(mode === "create" ? invForm(k) : <InvMasterList kind={k} />, mode === "create" ? `${INV_TITLES[k]} Creation` : `Select ${INV_TITLES[k]}`),
        }))),
        { label: "", gap: true },
        { label: "Quit", hotkey: "Q", onSelect: () => app.pop() },
    ]} />
  );
}

function MasterList({ kind }: { kind: "group" | "ledger" }) {
  const app = useApp();
  const options = kind === "group"
    ? app.groups.map((g) => ({ id: g.id, name: g.name, hint: g.reserved ? "predefined" : "" }))
    : app.ledgers.map((l) => ({ id: l.id, name: l.name, hint: l.group_name }));
  return (
    <div className="form narrow" data-form>
      <Field label={kind === "group" ? "Name of Group" : "Name of Ledger"}>
        <Picker autoFocus title={kind === "group" ? "List of Groups" : "List of Ledgers"} options={options} value={null}
          onChange={(id) => id && app.push(kind === "group" ? <GroupForm id={id} /> : <LedgerForm id={id} />, kind === "group" ? "Group Alteration" : "Ledger Alteration")} />
      </Field>
    </div>
  );
}

export function GroupForm({ id, initialName, onSaved }: { id?: number; initialName?: string; onSaved?: (id: number) => void }) {
  const app = useApp();
  const active = useActive();
  const existing = app.groups.find((g) => g.id === id);
  const [name, setName] = useState(existing?.name ?? initialName ?? "");
  const [parent, setParent] = useState<number | null>(existing?.parent_id ?? null);
  const parentGroup = app.groups.find((g) => g.id === parent);

  const save = async () => {
    if (!parent) return app.notify(existing?.reserved && !existing.parent_id ? "Primary groups cannot be altered" : "Choose the parent group", "error");
    try {
      const gid = await api.saveGroup(id ?? null, name, parent);
      await app.reload();
      app.notify(`Group ${name} saved`);
      app.pop();
      onSaved?.(gid);
    } catch (e) { app.notify(errText(e), "error"); }
  };
  useFormKeys(save);
  useKeys({ "Alt+D": () => { if (id) del(); } }, active);
  const del = async () => {
    if (!(await app.confirm(`Delete group ${name}?`))) return;
    try { await api.deleteGroup(id!); await app.reload(); app.notify("Group deleted"); app.pop(); } catch (e) { app.notify(errText(e), "error"); }
  };

  return (
    <div className="tform" data-form>
      <h2 className="form-title">{id ? "Group Alteration" : "Group Creation"}</h2>
      <div className="tf-top"><div className="tf-box"><b>Nature of Group</b><div className="tf-amt">{parentGroup ? `${parentGroup.nature}${parentGroup.affects_gross_profit ? " (affects gross profit)" : ""}` : ""}</div></div></div>
      <div className="tf-cols">
        <div className="tf-left">
          <Field label="Name"><input autoFocus value={name} onChange={(e) => setName(e.target.value)} disabled={existing?.reserved} /></Field>
          <Field label="Under">
            <Picker title="List of Groups" value={parent} onChange={setParent}
              options={app.groups.filter((g) => g.id !== id).map((g) => ({ id: g.id, name: g.name, hint: g.parent_id ? "" : "Primary" }))} />
          </Field>
        </div>
      </div>
      <p className="muted small">Ctrl+A accept{id ? " · Alt+D delete" : ""} · Esc quit</p>
    </div>
  );
}

export function LedgerForm({ id, initialName, onSaved, defaultGroup }: { id?: number; initialName?: string; onSaved?: (id: number) => void; defaultGroup?: string }) {
  const app = useApp();
  const active = useActive();
  const existing = app.ledgers.find((l) => l.id === id);
  const [l, setL] = useState<LedgerInput>(() => existing
    ? { ...existing, id: existing.id }
    : { id: null, name: initialName ?? "", alias: "", group_id: app.groups.find((g) => g.name === defaultGroup)?.id ?? 0, opening: 0, gstin: "", state_code: "", tax_type: null, address: "", bill_wise: null, credit_days: 0, tax_nature: "Taxable", currency_id: null, itc_blocked: false, itc_use: "Taxable" });
  const [creditDays, setCreditDays] = useState(existing ? String(existing.credit_days) : "0");
  const [opening, setOpening] = useState(existing ? fmt(Math.abs(existing.opening), true) : "");
  const [side, setSide] = useState(existing && existing.opening < 0 ? "Cr" : "Dr");
  const [states, setStates] = useState<[string, string][]>([]);
  useEffect(() => { api.gstStates().then(setStates); }, []);
  const party = useMemo(() => isUnder(app.groups, l.group_id, ["Sundry Debtors", "Sundry Creditors"]), [app.groups, l.group_id]);
  const duty = useMemo(() => isUnder(app.groups, l.group_id, ["Duties & Taxes"]), [app.groups, l.group_id]);
  const revenue = useMemo(() => ["Income", "Expenses"].includes(app.groups.find((g) => g.id === l.group_id)?.nature ?? ""), [app.groups, l.group_id]);

  const save = async () => {
    const p = parsePaise(opening);
    if (p === null || p < 0) return app.notify("Opening balance must be a positive amount (choose Dr or Cr)", "error");
    if (!l.group_id) return app.notify("Choose the group the ledger is under", "error");
    const days = Number(creditDays || "0");
    if (!Number.isInteger(days) || days < 0) return app.notify("Credit period must be a whole number of days", "error");
    try {
      const lid = await api.saveLedger({ ...l, opening: side === "Dr" ? p : -p, tax_type: duty ? l.tax_type : null, credit_days: days });
      await app.reload();
      app.notify(`Ledger ${l.name} saved`);
      app.pop();
      onSaved?.(lid);
    } catch (e) { app.notify(errText(e), "error"); }
  };
  useFormKeys(save);
  useKeys({ "Alt+D": () => { if (id) del(); } }, active);
  const del = async () => {
    if (!(await app.confirm(`Delete ledger ${l.name}?`))) return;
    try { await api.deleteLedger(id!); await app.reload(); app.notify("Ledger deleted"); app.pop(); } catch (e) { app.notify(errText(e), "error"); }
  };

  return (
    <div className="tform" data-form>
      <h2 className="form-title">{id ? "Ledger Alteration" : "Ledger Creation"}</h2>
      <div className="tf-top"><div className="tf-box"><b>Total Opening Balance</b><div className="tf-amt">{opening ? `${fmt(parsePaise(opening) ?? 0)} ${side}` : ""}</div></div></div>
      <div className="tf-cols">
      <div className="tf-left">
      <Field label="Name"><input autoFocus value={l.name} onChange={(e) => setL({ ...l, name: e.target.value })} /></Field>
      <Field label="Alias"><input value={l.alias} onChange={(e) => setL({ ...l, alias: e.target.value })} /></Field>
      <Field label="Under">
        <Picker title="List of Groups" value={l.group_id || null} onChange={(g) => setL({ ...l, group_id: g ?? 0 })}
          options={app.groups.map((g) => ({ id: g.id, name: g.name, hint: g.parent_id ? "" : "Primary" }))} />
      </Field>
      {duty && (
        <Field label="Type of duty/tax">
          <select value={l.tax_type ?? ""} onChange={(e) => setL({ ...l, tax_type: e.target.value || null })}>
            <option value="">Others</option><option>CGST</option><option>SGST</option><option>IGST</option><option value="CESS">Cess</option>
          </select>
        </Field>
      )}
      {revenue && (
        <Field label="GST nature of supplies" hint="Used on invoices booked to this ledger">
          <select value={l.tax_nature} onChange={(e) => setL({ ...l, tax_nature: e.target.value as TaxNature })}>
            <option value="Taxable">Taxable</option><option value="Exempt">Exempt</option>
            <option value="NilRated">Nil rated</option><option value="NonGst">Non-GST</option>
          </select>
        </Field>
      )}
      {revenue && (
        <Field label="ITC blocked (Sec 17(5))" hint="Purchases here carry no input credit">
          <select value={l.itc_blocked ? "Yes" : "No"} onChange={(e) => setL({ ...l, itc_blocked: e.target.value === "Yes" })}><option>No</option><option>Yes</option></select>
        </Field>
      )}
      {revenue && (
        <Field label="Inputs used for" hint="Rule 42 reversal: Exempt reverses all credit, Common reverses the exempt share">
          <select value={l.itc_use} onChange={(e) => setL({ ...l, itc_use: e.target.value as typeof l.itc_use })}>
            <option value="Taxable">Taxable supplies</option><option value="Exempt">Exempt supplies</option><option value="Common">Both (common)</option>
          </select>
        </Field>
      )}
      {app.currencies.length > 0 && (
        <Field label="Currency" hint="Foreign-currency ledgers need a foreign amount and rate on every voucher line">
          <select value={l.currency_id ?? ""} onChange={(e) => setL({ ...l, currency_id: e.target.value ? Number(e.target.value) : null })}>
            <option value="">{app.company?.currency ?? "INR"} (base)</option>
            {app.currencies.map((c) => <option key={c.id} value={c.id!}>{c.symbol}</option>)}
          </select>
        </Field>
      )}
      <Field label="Maintain balances bill-by-bill">
        <select value={l.bill_wise === null ? (party ? "Yes" : "No") : l.bill_wise ? "Yes" : "No"} onChange={(e) => setL({ ...l, bill_wise: e.target.value === "Yes" })}>
          <option>Yes</option><option>No</option>
        </select>
      </Field>
      {(l.bill_wise ?? party) && (
        <Field label="Default credit period (days)"><input className="num" value={creditDays} onChange={(e) => setCreditDays(e.target.value)} /></Field>
      )}
      </div>
      <div className="tf-right">
        <h3 className="tf-h">Mailing Details</h3>
        <Field label="Address"><input value={l.address} onChange={(e) => setL({ ...l, address: e.target.value })} /></Field>
        <Field label="State">
          <select value={l.state_code} onChange={(e) => setL({ ...l, state_code: e.target.value })}>
            <option value="">— Not applicable —</option>
            {states.map(([c, n]) => <option key={c} value={c}>{n} ({c})</option>)}
          </select>
        </Field>
        <h3 className="tf-h">Tax Registration Details</h3>
        <Field label="GSTIN/UIN"><input value={l.gstin} maxLength={15} onChange={(e) => setL({ ...l, gstin: e.target.value.toUpperCase() })} /></Field>
      </div>
      </div>
      <div className="tf-foot">      <Field label="Opening Balance">
        <span className="row">
          <input className="num" value={opening} onChange={(e) => setOpening(e.target.value)} />
          <select value={side} onChange={(e) => setSide(e.target.value)}><option>Dr</option><option>Cr</option></select>
        </span>
      </Field>
</div>
      <p className="muted small">Ctrl+A accept{id ? " · Alt+D delete" : ""} · Esc quit</p>
    </div>
  );
}
