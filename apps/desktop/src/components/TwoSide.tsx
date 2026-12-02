// Horizontal (T-format) statement: ←/→ choose side, ↑/↓ choose line, Enter drills into a group.
import { useState } from "react";
import type { Item } from "../api";
import { useKeys } from "../keyboard";
import { useActive, useApp } from "../context";
import { fmt } from "../format";

export interface SideLine { item?: Item; label?: string; amount?: number; strong?: boolean }

export function TwoSide({ leftHead, rightHead, left, right, leftTotal, rightTotal, onDrill, sub }: {
  leftHead: string; rightHead: string; left: SideLine[]; right: SideLine[];
  leftTotal: number; rightTotal: number; onDrill(item: Item): void;
  /** Second line of the column caption, e.g. "as at 31-Mar-27". */
  sub?: string;
}) {
  const active = useActive();
  const company = useApp().company?.name ?? "";
  const caption = <span className="cap"><b>{company}</b><br />{sub}</span>;
  const [side, setSide] = useState<0 | 1>(0);
  const [row, setRow] = useState(0);
  const n = Math.max(left.length, right.length);
  const cur = (side === 0 ? left : right)[row];
  useKeys({
    ArrowDown: () => setRow((r) => Math.min(r + 1, n - 1)),
    ArrowUp: () => setRow((r) => Math.max(r - 1, 0)),
    ArrowLeft: () => setSide(0),
    ArrowRight: () => setSide(1),
    Enter: () => { if (!cur?.item?.group_id) return false; onDrill(cur.item); },
  }, active);
  const cell = (l: SideLine | undefined, s: 0 | 1, i: number) => {
    const sel = s === side && i === row ? " sel" : "";
    const cls = `${l?.strong ? "strong" : ""}${sel}`;
    return <>
      <td className={`${cls} ${l?.item?.group_id ? "strong" : ""}`} onClick={() => { setSide(s); setRow(i); }} onDoubleClick={() => l?.item?.group_id && onDrill(l.item)}>{l?.item?.name ?? l?.label ?? ""}</td>
      <td className={`num ${cls}`}>{l ? fmt(l.item?.amount ?? l.amount ?? 0, !l.item && l.amount === undefined) : ""}</td>
    </>;
  };
  return (
    <div className="table-wrap">
      <table className="grid two-side">
        <colgroup><col /><col style={{ width: "150px" }} /><col /><col style={{ width: "150px" }} /></colgroup>
        <thead><tr><th className="sp">{leftHead}</th><th className="num">{sub && caption}</th><th className="sp divider">{rightHead}</th><th className="num">{sub && caption}</th></tr></thead>
        <tbody>
          {Array.from({ length: n }, (_, i) => <tr key={i}>{cell(left[i], 0, i)}{cell(right[i], 1, i)}</tr>)}
          <tr className="fill"><td /><td /><td /><td /></tr>
        </tbody>
        <tfoot><tr><td className="sp">Total</td><td className="num">{fmt(leftTotal)}</td><td className="sp">Total</td><td className="num">{fmt(rightTotal)}</td></tr></tfoot>
      </table>
    </div>
  );
}
