// Manufacturing: bills of material and production (posts a Stock Journal).
import { useEffect, useState } from "react";
import { api, errText, Bom } from "../api";
import { useApp, useActive } from "../context";
import { Table } from "../components/Table";
import { Picker } from "../components/Picker";
import { Field, useFormKeys } from "../components/Form";
import { useKeys } from "../keyboard";
import { fmtQty, parseDate, parseQty, showDate } from "../format";

const ROWS = 6;

function BomForm({ bom }: { bom?: Bom }) {
  const app = useApp();
  const items = app.inv.items;
  const opts = items.map((i) => ({ id: i.id, name: i.name }));
  const unit = (id: number | null) => items.find((i) => i.id === id)?.unit ?? "";
  const [finished, setFinished] = useState<number | null>(bom?.finished_item_id ?? null);
  const [out, setOut] = useState(bom ? fmtQty(bom.output_qty) : "1");
  const [comp, setComp] = useState<{ id: number | null; qty: string }[]>(
    Array.from({ length: ROWS }, (_, i) => bom?.components[i] ? { id: bom.components[i].item_id, qty: fmtQty(bom.components[i].qty) } : { id: null, qty: "" }));
  const set = (i: number, v: Partial<{ id: number | null; qty: string }>) => setComp(comp.map((c, j) => j === i ? { ...c, ...v } : c));
  const save = async () => {
    const o = parseQty(out);
    const used = comp.filter((c) => c.id !== null);
    const qtys = used.map((c) => parseQty(c.qty));
    if (finished === null || !o || qtys.some((q) => !q)) { app.notify("Choose the finished item and enter positive quantities", "error"); return; }
    try {
      await api.saveBom(finished, o, used.map((c, i) => ({ item_id: c.id!, qty: qtys[i]! })));
      app.notify("Bill of material saved"); app.pop();
    } catch (e) { app.notify(errText(e), "error"); }
  };
  useFormKeys(save);
  return (
    <div className="form" data-form>
      <h2 className="form-title">Bill of Material</h2>
      <Field label="Finished item"><Picker autoFocus title="Stock items" value={finished} onChange={setFinished} options={opts} /></Field>
      <Field label="Quantity made per batch" hint={unit(finished)}><input value={out} onChange={(e) => setOut(e.target.value)} /></Field>
      {comp.map((c, i) => (
        <div key={i} className="row">
          <Field label={`Component ${i + 1}`}><Picker allowEmpty title="Stock items" value={c.id} onChange={(id) => set(i, { id })} options={opts.filter((o) => o.id !== finished)} /></Field>
          <Field label={`Quantity ${i + 1}`} hint={unit(c.id)}><input value={c.qty} onChange={(e) => set(i, { qty: e.target.value })} /></Field>
        </div>
      ))}
      <p className="muted small">Ctrl+A accept - Esc quit. Leave unused component rows empty.</p>
    </div>
  );
}

function ProduceForm({ bom }: { bom: Bom }) {
  const app = useApp();
  const [qty, setQty] = useState("");
  const [date, setDate] = useState(showDate(app.vDate));
  const [godown, setGodown] = useState<number | null>(1);
  const name = app.inv.items.find((i) => i.id === bom.finished_item_id)?.name ?? "";
  const save = async () => {
    const q = parseQty(qty), d = parseDate(date, app.vDate);
    if (!q || q < 0 || !d || godown === null) { app.notify("Enter a quantity, a valid date and a godown", "error"); return; }
    try {
      await api.produce(bom.finished_item_id, q, d, godown);
      app.notify(`Produced ${fmtQty(q)} ${name}`); app.pop();
    } catch (e) { app.notify(errText(e), "error"); }
  };
  useFormKeys(save);
  return (
    <div className="form narrow" data-form>
      <h2 className="form-title">Production - {name}</h2>
      <Field label="Quantity produced"><input autoFocus value={qty} onChange={(e) => setQty(e.target.value)} /></Field>
      <Field label="Date"><input value={date} onChange={(e) => setDate(e.target.value)} /></Field>
      <Field label="Godown"><Picker title="Godowns" value={godown} onChange={setGodown} options={app.inv.godowns.map((g) => ({ id: g.id, name: g.name }))} /></Field>
      <p className="muted small">Components are taken from the same godown at average cost. Ctrl+A accept - Esc quit</p>
    </div>
  );
}

export function Manufacturing() {
  const app = useApp();
  const active = useActive();
  const [rows, setRows] = useState<Bom[]>([]);
  const load = () => api.boms().then(setRows).catch((e) => app.notify(errText(e), "error"));
  useEffect(() => { if (active) load(); }, [active]);
  const name = (id: number) => app.inv.items.find((i) => i.id === id)?.name ?? "";
  const del = async (b: Bom) => {
    if (!(await app.confirm(`Delete the bill of material for ${name(b.finished_item_id)}?`))) return;
    try { await api.deleteBom(b.finished_item_id); load(); } catch (e) { app.notify(errText(e), "error"); }
  };
  useKeys({ "Alt+C": () => app.push(<BomForm />, "Bill of Material") }, active);
  return (
    <div className="report">
      <h2 className="report-title">Manufacturing</h2>
      <Table rows={rows} empty="No bills of material - Alt+C to add one"
        cols={[
          { head: "Finished item", cell: (b) => name(b.finished_item_id) },
          { head: "Per batch", cell: (b) => fmtQty(b.output_qty), num: true, width: "110px" },
          { head: "Components", cell: (b) => b.components.map((c) => `${name(c.item_id)} x ${fmtQty(c.qty)}`).join(", ") },
        ]}
        onEnter={(b) => app.push(<ProduceForm bom={b} />, "Production")}
        extraKeys={(b) => ({
          "Alt+E": () => { if (b) app.push(<BomForm bom={b} />, "Bill of Material"); },
          "Alt+D": () => { if (b) del(b); },
        })} />
      <p className="muted small">Enter produce - Alt+C new - Alt+E edit - Alt+D delete. Production posts a Stock Journal; cancel it from the Day Book to undo.</p>
    </div>
  );
}
