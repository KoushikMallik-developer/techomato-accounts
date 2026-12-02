// Form helpers: Enter advances to the next field (Tally style); Enter on the last
// field or Ctrl+A asks to accept.
import { ReactNode } from "react";
import { focusNext, KeyMap, SHORTCUTS, useKeys } from "../keyboard";
import { useActive, useApp } from "../context";

/** Tally-style Enter: next field, or ask to accept on the last one. */
export function formEnter(e: KeyboardEvent, accept: () => void): boolean | void {
  const t = e.target as HTMLElement;
  if (t.tagName === "TEXTAREA" || t.tagName === "BUTTON") return false;
  if (!focusNext(t)) accept();
}

export function useFormKeys(save: () => void | Promise<void>, extra: KeyMap = {}) {
  const active = useActive();
  const app = useApp();
  const accept = async () => { if (await app.confirm("Accept?")) await save(); };
  useKeys({
    Enter: (e) => formEnter(e, accept),
    [SHORTCUTS.accept]: () => { accept(); },
    ...extra,
  }, active);
}

export function Field({ label, children, hint }: { label: string; children: ReactNode; hint?: string }) {
  return (
    <label className="field">
      <span className="field-label">{label}</span>
      <span className="field-sep">:</span>
      <span className="field-input">{children}</span>
      {hint && <span className="field-hint muted">{hint}</span>}
    </label>
  );
}
