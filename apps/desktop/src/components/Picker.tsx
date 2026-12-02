// Type-ahead selection field ("List of Ledger Accounts" style). Typing filters the list,
// arrows move, Enter accepts and advances to the next field, Alt+C creates a new master.
import { useEffect, useMemo, useRef, useState } from "react";
import { focusNext, useKeys, SHORTCUTS } from "../keyboard";
import { useActive } from "../context";

export interface Option { id: number; name: string; hint?: string }

interface Props {
  options: Option[];
  value: number | null;
  onChange(id: number | null): void;
  title: string;
  onCreate?: (typed: string) => void;
  autoFocus?: boolean;
  allowEmpty?: boolean;
  /** Called when Enter is pressed on an empty field (e.g. end of entry lines). */
  onEmptyEnter?: () => void;
  className?: string;
}

export function Picker({ options, value, onChange, title, onCreate, autoFocus, allowEmpty, onEmptyEnter, className }: Props) {
  const active = useActive();
  const current = options.find((o) => o.id === value);
  const [text, setText] = useState(current?.name ?? "");
  const [open, setOpen] = useState(false);
  const [sel, setSel] = useState(0);
  // Arrow keys used since the field got focus: Enter then means "take the highlighted item", even when the field is empty.
  const [moved, setMoved] = useState(false);
  const ref = useRef<HTMLInputElement>(null);

  useEffect(() => { if (!open) setText(current?.name ?? ""); }, [current?.name, open]);

  const list = useMemo(() => {
    const t = text.trim().toLowerCase();
    if (!open || !t || t === current?.name.toLowerCase()) return options;
    const starts = options.filter((o) => o.name.toLowerCase().startsWith(t));
    const has = options.filter((o) => !o.name.toLowerCase().startsWith(t) && (o.name.toLowerCase().includes(t) || o.hint?.toLowerCase().includes(t)));
    return [...starts, ...has];
  }, [options, text, open, current?.name]);

  const accept = () => {
    const el = ref.current!;
    const wantsHighlighted = !allowEmpty && !onEmptyEnter; // a required pick: Enter takes the highlighted item
    if (!text.trim() && !(moved || wantsHighlighted && list[sel])) {
      if (allowEmpty) onChange(null);
      setOpen(false);
      if (onEmptyEnter) onEmptyEnter(); else focusNext(el);
      return;
    }
    const pick = list[sel] ?? options.find((o) => o.name.toLowerCase() === text.trim().toLowerCase());
    if (!pick) return;
    onChange(pick.id);
    setText(pick.name);
    setOpen(false);
    setTimeout(() => focusNext(el), 0);
  };

  useKeys(
    open
      ? {
          ArrowDown: () => { setMoved(true); setSel((s) => Math.min(s + 1, list.length - 1)); },
          ArrowUp: () => { setMoved(true); setSel((s) => Math.max(s - 1, 0)); },
          PageDown: () => { setMoved(true); setSel((s) => Math.min(s + 10, list.length - 1)); },
          PageUp: () => { setMoved(true); setSel((s) => Math.max(s - 10, 0)); },
          Enter: () => accept(),
          Escape: () => {
            // Unedited field: let Esc through so the screen can go back (Tally behaviour).
            const edited = text !== (current?.name ?? "");
            setOpen(false);
            setText(current?.name ?? "");
            if (!edited) return false;
          },
          [SHORTCUTS.createMaster]: () => { if (!onCreate) return false; setOpen(false); onCreate(text.trim()); },
        }
      : {},
    active && open,
    false,
    1,
  );

  return (
    <div className={`picker ${className ?? ""}`}>
      <input
        ref={ref}
        autoFocus={autoFocus}
        value={text}
        aria-label={title}
        onFocus={(e) => { setOpen(true); setMoved(false); setSel(Math.max(0, options.findIndex((o) => o.id === value))); e.target.select(); }}
        onBlur={() => setTimeout(() => setOpen(false), 150)}
        onChange={(e) => { setText(e.target.value); setSel(0); setMoved(false); setOpen(true); }}
      />
      {open && (
        <div className="picker-list" role="listbox" aria-label={title}>
          <div className="picker-title">{title}{onCreate && <span className="muted"> · Alt+C Create</span>}</div>
          {list.length === 0 && <div className="picker-empty">No match{onCreate ? " — press Alt+C to create" : ""}</div>}
          {list.slice(0, 200).map((o, i) => (
            <div
              key={o.id}
              role="option"
              aria-selected={i === sel}
              className={`picker-opt${i === sel ? " sel" : ""}`}
              ref={i === sel ? (el) => el?.scrollIntoView({ block: "nearest" }) : undefined}
              onMouseDown={(e) => { e.preventDefault(); setSel(i); onChange(o.id); setText(o.name); setOpen(false); }}
            >
              <span>{o.name}</span>
              {o.hint && <span className="muted">{o.hint}</span>}
            </div>
          ))}
        </div>
      )}
    </div>
  );
}
