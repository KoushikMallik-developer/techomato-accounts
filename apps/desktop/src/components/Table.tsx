// Keyboard-navigable report table: arrows/PageUp/PageDown move, Enter drills down.
import { ReactNode, useEffect, useState } from "react";
import { useKeys } from "../keyboard";
import { useActive } from "../context";

export interface Col<T> { head: string; cell(r: T): ReactNode; num?: boolean; width?: string }

interface Props<T> {
  cols: Col<T>[];
  rows: T[];
  onEnter?: (r: T) => void;
  foot?: ReactNode[];
  extraKeys?: (r: T | undefined) => Record<string, () => void>;
  rowClass?: (r: T) => string;
  empty?: string;
}

export function Table<T>({ cols, rows, onEnter, foot, extraKeys, rowClass, empty }: Props<T>) {
  const active = useActive();
  const [sel, setSel] = useState(0);
  useEffect(() => { if (sel >= rows.length) setSel(Math.max(0, rows.length - 1)); }, [rows.length, sel]);
  const clamp = (n: number) => Math.max(0, Math.min(rows.length - 1, n));
  useKeys({
    ArrowDown: () => setSel((s) => clamp(s + 1)),
    ArrowUp: () => setSel((s) => clamp(s - 1)),
    PageDown: () => setSel((s) => clamp(s + 20)),
    PageUp: () => setSel((s) => clamp(s - 20)),
    "Ctrl+Home": () => setSel(0),
    "Ctrl+End": () => setSel(rows.length - 1),
    Enter: () => { if (!onEnter || !rows[sel]) return false; onEnter(rows[sel]); },
    ...(extraKeys ? extraKeys(rows[sel]) : {}),
  }, active);

  return (
    <div className="table-wrap">
      <table className="grid">
        <thead>
          <tr>{cols.map((c, i) => <th key={i} className={c.num ? "num" : ""} style={{ width: c.width }}>{c.head}</th>)}</tr>
        </thead>
        <tbody>
          {rows.length === 0 && <tr><td colSpan={cols.length} className="muted center">{empty ?? "No entries for this period"}</td></tr>}
          {rows.map((r, i) => (
            <tr
              key={i}
              className={`${i === sel ? "sel" : ""} ${rowClass?.(r) ?? ""}`}
              ref={i === sel ? (el) => el?.scrollIntoView({ block: "nearest" }) : undefined}
              onClick={() => setSel(i)}
              onDoubleClick={() => onEnter?.(r)}
            >
              {cols.map((c, j) => <td key={j} className={c.num ? "num" : ""}>{c.cell(r)}</td>)}
            </tr>
          ))}
        </tbody>
        {foot && (
          <tfoot>
            <tr>{foot.map((f, i) => <td key={i} className={cols[i]?.num ? "num" : ""}>{f}</td>)}</tr>
          </tfoot>
        )}
      </table>
    </div>
  );
}
