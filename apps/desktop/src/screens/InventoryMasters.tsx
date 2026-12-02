// Inventory masters: stock groups, stock items, units, godowns.
import { useState } from "react";
import { api, errText, StockItemInput, TaxNature } from "../api";
import { useApp, useActive } from "../context";
import { Picker } from "../components/Picker";
import { Field, useFormKeys } from "../components/Form";
import { fmt, fmtQty, lineAmount, parsePaise, parseQty, parseRate, showRate } from "../format";
import { useKeys } from "../keyboard";

export type InvKind = "stockGroup" | "stockItem" | "unit" | "godown";
export const INV_TITLES: Record<InvKind, string> = { stockGroup: "Stock Group", stockItem: "Stock Item", unit: "Unit", godown: "Godown" };

export function invForm(kind: InvKind, id?: number, initialName?: string, onSaved?: (id: number) => void) {
  switch (kind) {
    case "stockGroup": return <NodeForm kind="stockGroup" id={id} initialName={initialName} onSaved={onSaved} />;
    case "godown": return <NodeForm kind="godown" id={id} initialName={initialName} onSaved={onSaved} />;
    case "unit": return <UnitForm id={id} initialName={initialName} onSaved={onSaved} />;
    case "stockItem": return <StockItemForm id={id} initialName={initialName} onSaved={onSaved} />;
  }
}

/** "Alter" entry point: pick an existing master, then open its form. */
export function InvMasterList({ kind }: { kind: InvKind }) {
  const app = useApp();
  const options = kind === "stockItem" ? app.inv.items.map((i) => ({ id: i.id, name: i.name, hint: i.group_name ?? "" }))
    : kind === "unit" ? app.inv.units.map((u) => ({ id: u.id, name: u.symbol, hint: u.name }))
    : (kind === "godown" ? app.inv.godowns : app.inv.groups).map((g) => ({ id: g.id, name: g.name }));
  return (
    <div className="form narrow" data-form>
      <Field label={`Name of ${INV_TITLES[kind]}`}>
        <Picker autoFocus title={`List of ${INV_TITLES[kind]}s`} options={options} value={null}
          onChange={(id) => id && app.push(invForm(kind, id), `${INV_TITLES[kind]} Alteration`)} />
      </Field>
    </div>
  );
}

function NodeForm({ kind, id, initialName, onSaved }: { kind: "stockGroup" | "godown"; id?: number; initialName?: string; onSaved?: (id: number) => void }) {
  const app = useApp();
  const list = kind === "godown" ? app.inv.godowns : app.inv.groups;
  const existing = list.find((n) => n.id === id);
  const [name, setName] = useState(existing?.name ?? initialName ?? "");
  const [parent, setParent] = useState<number | null>(existing?.parent_id ?? null);
  const save = async () => {
    try {
      const nid = kind === "godown" ? await api.saveGodown(id ?? null, name, parent) : await api.saveStockGroup(id ?? null, name, parent);
      await app.reload();
      app.notify(`${INV_TITLES[kind]} ${name} saved`);
      app.pop();
      onSaved?.(nid);
    } catch (e) { app.notify(errText(e), "error"); }
  };
  useFormKeys(save);
  return (
    <div className="form narrow" data-form>
      <h2 className="form-title">{INV_TITLES[kind]} {id ? "Alteration" : "Creation"}</h2>
      <Field label="Name"><input autoFocus value={name} onChange={(e) => setName(e.target.value)} /></Field>
      <Field label="Under">
        <Picker title={`List of ${INV_TITLES[kind]}s`} value={parent} onChange={setParent} allowEmpty
          options={list.filter((n) => n.id !== id).map((n) => ({ id: n.id, name: n.name }))} />
      </Field>
      <p className="muted small">Leave "Under" empty for Primary · Ctrl+A accept · Esc quit</p>
    </div>
  );
}

function UnitForm({ id, initialName, onSaved }: { id?: number; initialName?: string; onSaved?: (id: number) => void }) {
  const app = useApp();
  const existing = app.inv.units.find((u) => u.id === id);
  const [symbol, setSymbol] = useState(existing?.symbol ?? initialName ?? "");
  const [name, setName] = useState(existing?.name ?? "");
  const [decimals, setDecimals] = useState(String(existing?.decimals ?? 0));
  const [uqc, setUqc] = useState(existing?.uqc ?? "");
  const save = async () => {
    try {
      const uid = await api.saveUnit(id ?? null, symbol, name, Number(decimals), uqc);
      await app.reload();
      app.notify(`Unit ${symbol} saved`);
      app.pop();
      onSaved?.(uid);
    } catch (e) { app.notify(errText(e), "error"); }
  };
  useFormKeys(save);
  return (
    <div className="form narrow" data-form>
      <h2 className="form-title">Unit {id ? "Alteration" : "Creation"}</h2>
      <Field label="Symbol"><input autoFocus value={symbol} onChange={(e) => setSymbol(e.target.value)} /></Field>
      <Field label="Formal name"><input value={name} onChange={(e) => setName(e.target.value)} /></Field>
      <Field label="Number of decimal places">
        <select value={decimals} onChange={(e) => setDecimals(e.target.value)}>{[0, 1, 2, 3].map((d) => <option key={d}>{d}</option>)}</select>
      </Field>
      <Field label="UQC (GST unit code)" hint="e.g. NOS, KGS, PCS, MTR, LTR, BOX"><input value={uqc} maxLength={3} onChange={(e) => setUqc(e.target.value.toUpperCase())} /></Field>
    </div>
  );
}

function StockItemForm({ id, initialName, onSaved }: { id?: number; initialName?: string; onSaved?: (id: number) => void }) {
  const app = useApp();
  const active = useActive();
  const ex = app.inv.items.find((i) => i.id === id);
  const [it, setIt] = useState<StockItemInput>(ex ? { ...ex } : {
    id: null, name: initialName ?? "", group_id: null, unit_id: app.inv.units[0]?.id ?? 0, hsn: "", gst_rate_bp: 0,
    valuation: "Avg", reorder_level: 0, opening_qty: 0, opening_value: 0, tax_nature: "Taxable",
  });
  const [gst, setGst] = useState(ex ? showRate(ex.gst_rate_bp) : "");
  const [reorder, setReorder] = useState(ex ? fmtQty(ex.reorder_level) : "");
  const [openQty, setOpenQty] = useState(ex ? fmtQty(ex.opening_qty) : "");
  const [openRate, setOpenRate] = useState(ex && ex.opening_qty ? fmt(Math.round(ex.opening_value * 1000 / ex.opening_qty)) : "");
  const unit = app.inv.units.find((u) => u.id === it.unit_id);
  const q = parseQty(openQty) ?? 0, r = parsePaise(openRate) ?? 0;

  const save = async () => {
    const gstBp = parseRate(gst || "0"), rl = parseQty(reorder), oq = parseQty(openQty), orate = parsePaise(openRate);
    if (gstBp === null || rl === null || oq === null || orate === null) return app.notify("Check GST rate, reorder level and opening stock", "error");
    if (unit && (Math.abs(oq) % 10 ** (3 - unit.decimals)) !== 0) return app.notify(`${unit.symbol} allows ${unit.decimals} decimal places`, "error");
    try {
      const iid = await api.saveStockItem({ ...it, gst_rate_bp: it.tax_nature === "Taxable" ? gstBp : 0, reorder_level: rl, opening_qty: oq, opening_value: lineAmount(oq, orate) });
      await app.reload();
      app.notify(`Stock item ${it.name} saved`);
      app.pop();
      onSaved?.(iid);
    } catch (e) { app.notify(errText(e), "error"); }
  };
  useFormKeys(save);
  useKeys({ "Alt+D": () => { if (id) del(); } }, active);
  const del = async () => {
    if (!(await app.confirm(`Delete stock item ${it.name}?`))) return;
    try { await api.deleteStockItem(id!); await app.reload(); app.notify("Stock item deleted"); app.pop(); } catch (e) { app.notify(errText(e), "error"); }
  };

  return (
    <div className="form narrow" data-form>
      <h2 className="form-title">Stock Item {id ? "Alteration" : "Creation"}</h2>
      <Field label="Name"><input autoFocus value={it.name} onChange={(e) => setIt({ ...it, name: e.target.value })} /></Field>
      <Field label="Under">
        <Picker title="List of Stock Groups" value={it.group_id} allowEmpty onChange={(g) => setIt({ ...it, group_id: g })}
          options={app.inv.groups.map((g) => ({ id: g.id, name: g.name }))}
          onCreate={(t) => app.push(invForm("stockGroup", undefined, t, (g) => setIt((x) => ({ ...x, group_id: g }))), "Stock Group Creation")} />
      </Field>
      <Field label="Units">
        <Picker title="List of Units" value={it.unit_id || null} onChange={(u) => setIt({ ...it, unit_id: u ?? 0 })}
          options={app.inv.units.map((u) => ({ id: u.id, name: u.symbol, hint: u.name }))}
          onCreate={(t) => app.push(invForm("unit", undefined, t, (u) => setIt((x) => ({ ...x, unit_id: u }))), "Unit Creation")} />
      </Field>
      <Field label="HSN/SAC"><input value={it.hsn} onChange={(e) => setIt({ ...it, hsn: e.target.value })} /></Field>
      <Field label="GST nature">
        <select value={it.tax_nature} onChange={(e) => setIt({ ...it, tax_nature: e.target.value as TaxNature })}>
            <option value="Taxable">Taxable</option><option value="Exempt">Exempt</option>
            <option value="NilRated">Nil rated</option><option value="NonGst">Non-GST</option>
          </select>
      </Field>
      {it.tax_nature === "Taxable" && (
        <Field label="GST rate %" hint="Used when the HSN/SAC rate master has no entry for the invoice date">
          <input className="num" value={gst} onChange={(e) => setGst(e.target.value)} />
        </Field>
      )}
      <Field label="Costing method">
        <select value={it.valuation} onChange={(e) => setIt({ ...it, valuation: e.target.value as "Avg" | "FIFO" })}>
          <option value="Avg">Average cost</option><option value="FIFO">FIFO</option>
        </select>
      </Field>
      <Field label="Reorder level"><input className="num" value={reorder} onChange={(e) => setReorder(e.target.value)} /></Field>
      <Field label="Opening quantity" hint="Held in Main Location"><input className="num" value={openQty} onChange={(e) => setOpenQty(e.target.value)} /></Field>
      <Field label="Opening rate"><input className="num" value={openRate} onChange={(e) => setOpenRate(e.target.value)} /></Field>
      <Field label="Opening value"><span className="ro">{fmt(lineAmount(q, r))}</span></Field>
      <p className="muted small">Ctrl+A accept{id ? " · Alt+D delete" : ""} · Alt+C create group/unit · Esc quit</p>
    </div>
  );
}
