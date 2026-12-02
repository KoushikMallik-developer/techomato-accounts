// Vertical keyboard menu: arrows move, Enter selects, the underlined letter jumps.
import { useState } from "react";
import { useKeys } from "../keyboard";
import { useActive } from "../context";

export interface MenuItem { label: string; hotkey?: string; onSelect?: () => void; heading?: boolean; disabled?: boolean; gap?: boolean }

export function Menu({ title, items }: { title: string; items: MenuItem[] }) {
  const active = useActive();
  const selectable = items.map((it, i) => (!it.heading && !it.gap && !it.disabled ? i : -1)).filter((i) => i >= 0);
  const [sel, setSel] = useState(selectable[0] ?? 0);
  const move = (d: number) => {
    const pos = selectable.indexOf(sel);
    setSel(selectable[(pos + d + selectable.length) % selectable.length]);
  };
  const keys: Record<string, () => void> = {
    ArrowDown: () => move(1),
    ArrowUp: () => move(-1),
    Home: () => setSel(selectable[0]),
    End: () => setSel(selectable[selectable.length - 1]),
    Enter: () => items[sel]?.onSelect?.(),
  };
  for (const it of items) {
    if (it.hotkey && !it.heading && !it.disabled) keys[it.hotkey.toUpperCase()] = () => it.onSelect?.();
  }
  useKeys(keys, active);

  return (
    <div className="menu" role="menu" aria-label={title}>
      <div className="menu-title">{title}</div>
      {items.map((it, i) =>
        it.gap ? <div key={i} className="menu-gap" /> : it.heading ? (
          <div key={i} className="menu-heading">{it.label}</div>
        ) : (
          <div
            key={i}
            role="menuitem"
            aria-disabled={it.disabled}
            className={`menu-item${i === sel ? " sel" : ""}${it.disabled ? " disabled" : ""}`}
            onMouseEnter={() => !it.disabled && setSel(i)}
            onClick={() => !it.disabled && it.onSelect?.()}
          >
            {label(it)}
          </div>
        ),
      )}
    </div>
  );
}

function label(it: MenuItem) {
  if (!it.hotkey) return it.label;
  const i = it.label.toUpperCase().indexOf(it.hotkey.toUpperCase());
  if (i < 0) return <>{it.label} <span className="hk">({it.hotkey})</span></>;
  return <>{it.label.slice(0, i)}<b className="hk">{it.label[i]}</b>{it.label.slice(i + 1)}</>;
}
