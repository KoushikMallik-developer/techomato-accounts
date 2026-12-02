// Item lines (stock item, godown, quantity, rate, amount, optional GST %). Used by item
// invoices and the stock journal. Grows automatically; Enter on an empty item leaves it.
import { useApp } from "../context";
import { Picker } from "./Picker";
import { fmt, fmtQty, lineAmount, parsePaise, parseQty, showRate } from "../format";
import { invForm } from "../screens/InventoryMasters";

export interface ItemRow { item: number | null; godown: number; qty: string; rate: string; gst: string }
export const emptyItemRow = (godown = 1): ItemRow => ({ item: null, godown, qty: "", rate: "", gst: "" });

export function itemRowAmount(r: ItemRow): number {
  return lineAmount(parseQty(r.qty) ?? 0, parsePaise(r.rate) ?? 0);
}

interface Props {
  rows: ItemRow[];
  setRows(update: (rows: ItemRow[]) => ItemRow[]): void;
  showGst: boolean;
  title?: string;
  autoFocus?: boolean;
  onLeave(): void;
  touch(): void;
  /** Extra cell per row (e.g. tax), rendered last. */
  extra?: (r: ItemRow) => React.ReactNode;
  /** Effective GST rate (bp) for an item on the voucher date (rate master, then item). */
  resolveRate?: (itemId: number) => Promise<number>;
}

export function ItemTable({ rows, setRows, showGst, title = "Name of Item", autoFocus, onLeave, touch, extra, resolveRate }: Props) {
  const app = useApp();
  const multiGodown = app.inv.godowns.length > 1;
  const set = (i: number, patch: Partial<ItemRow>) => {
    touch();
    setRows((rs) => {
      const next = rs.map((r, j) => (j === i ? { ...r, ...patch } : r));
      if (patch.item) {
        const it = app.inv.items.find((x) => x.id === patch.item);
        if (it && !rs[i].gst) next[i].gst = showRate(it.gst_rate_bp);
      }
      if (next[next.length - 1].item) next.push(emptyItemRow(next[next.length - 1].godown));
      return next;
    });
    if (patch.item && resolveRate && showGst) {
      const itemId = patch.item;
      resolveRate(itemId).then((bp) => setRows((rs) => rs.map((r, j) => (j === i && r.item === itemId ? { ...r, gst: showRate(bp) } : r)))).catch(() => {});
    }
  };
  const options = app.inv.items.map((i) => ({ id: i.id, name: i.name, hint: `${i.unit}${i.group_name ? " · " + i.group_name : ""}` }));
  const total = rows.reduce((s, r) => s + (r.item ? itemRowAmount(r) : 0), 0);
  const totalQty = rows.reduce((s, r) => s + (r.item ? parseQty(r.qty) ?? 0 : 0), 0);
  const units = new Set(rows.filter((r) => r.item).map((r) => app.inv.items.find((i) => i.id === r.item)?.unit));

  return (
    <table className="v-lines items">
      <thead>
        <tr>
          <th>{title}</th>
          {multiGodown && <th>Godown</th>}
          <th className="num">Quantity</th><th className="num">Rate</th><th className="num">Amount</th>
          {showGst && <th className="num">GST %</th>}
          {extra && <th className="num">Tax</th>}
        </tr>
      </thead>
      <tbody>
        {rows.map((r, i) => {
          const it = app.inv.items.find((x) => x.id === r.item);
          return (
            <tr key={i}>
              <td><Picker autoFocus={autoFocus && i === 0} title="List of Stock Items" options={options} value={r.item} allowEmpty
                onChange={(id) => set(i, { item: id })} onEmptyEnter={onLeave}
                onCreate={(t) => app.push(invForm("stockItem", undefined, t, (id) => set(i, { item: id })), "Stock Item Creation")} /></td>
              {multiGodown && (
                <td>
                  <select value={r.godown} disabled={!r.item} onChange={(e) => set(i, { godown: Number(e.target.value) })}>
                    {app.inv.godowns.map((g) => <option key={g.id} value={g.id}>{g.name}</option>)}
                  </select>
                </td>
              )}
              <td><span className="qty-cell"><input className="num" value={r.qty} disabled={!r.item} onChange={(e) => set(i, { qty: e.target.value })} />{it && <span className="muted small">{it.unit}</span>}</span></td>
              <td><input className="num" value={r.rate} disabled={!r.item} onChange={(e) => set(i, { rate: e.target.value })} /></td>
              <td className="num">{r.item ? fmt(itemRowAmount(r)) : ""}</td>
              {showGst && <td><input className="num rate" value={r.gst} disabled={!r.item} onChange={(e) => set(i, { gst: e.target.value })} /></td>}
              {extra && <td className="num">{r.item ? extra(r) : ""}</td>}
            </tr>
          );
        })}
      </tbody>
      <tfoot>
        <tr>
          <td>Total</td>
          {multiGodown && <td />}
          <td className="num">{units.size === 1 ? fmtQty(totalQty, [...units][0]) : ""}</td>
          <td /><td className="num">{fmt(total)}</td>
          {showGst && <td />}
          {extra && <td />}
        </tr>
      </tfoot>
    </table>
  );
}
