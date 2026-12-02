// Centralised keyboard handling. Screens and modals register key maps as layers;
// the top-most active layer gets first refusal, then lower layers, then globals.
// Shortcut bindings live in one table (SHORTCUTS) so they can be reconfigured.
import { useEffect, useRef } from "react";

export type KeyHandler = (e: KeyboardEvent) => boolean | void | Promise<unknown>;
export type KeyMap = Record<string, KeyHandler>;

interface Layer { id: number; keys: React.MutableRefObject<KeyMap>; active: React.MutableRefObject<boolean>; modal: boolean; priority: number }
const layers: Layer[] = [];
let nextId = 1;

/** Canonical key name: "Ctrl+A", "Alt+C", "F5", "Escape", "Enter", "Shift+Tab", "a". */
export function keyName(e: KeyboardEvent): string {
  let k = e.key.length === 1 ? e.key.toUpperCase() : e.key;
  if (k === " ") k = "Space";
  const mods = [e.ctrlKey && "Ctrl", e.altKey && "Alt", e.shiftKey && e.key.length > 1 && "Shift"].filter(Boolean);
  return [...mods, k].join("+");
}

function isTyping(e: KeyboardEvent) {
  const t = e.target as HTMLElement | null;
  return !!t && (t.tagName === "INPUT" || t.tagName === "TEXTAREA" || t.tagName === "SELECT");
}

function dispatch(e: KeyboardEvent) {
  const name = keyName(e);
  // While typing, plain characters belong to the field.
  const plainChar = !e.ctrlKey && !e.altKey && e.key.length === 1;
  if (plainChar && isTyping(e)) return;
  for (let i = layers.length - 1; i >= 0; i--) {
    const l = layers[i];
    if (!l.active.current) continue;
    const h = l.keys.current[name];
    if (h && h(e) !== false) {
      e.preventDefault();
      e.stopPropagation();
      return;
    }
    if (l.modal) return; // modal layers swallow everything below them
  }
  // Block browser defaults that make no sense in an accounting app.
  if (/^F([1-9]|1[0-2])$/.test(name) || name === "Ctrl+P" || name === "Ctrl+R") e.preventDefault();
}
window.addEventListener("keydown", dispatch, true);

/**
 * Register a key map for the component's lifetime. Latest keys are always used.
 * Higher `priority` layers (open pickers = 1, modals = 2) are consulted first.
 */
export function useKeys(keys: KeyMap, active = true, modal = false, priority = modal ? 2 : 0) {
  const keysRef = useRef(keys);
  keysRef.current = keys;
  const activeRef = useRef(active);
  activeRef.current = active;
  useEffect(() => {
    const layer: Layer = { id: nextId++, keys: keysRef, active: activeRef, modal, priority };
    layers.push(layer);
    layers.sort((a, b) => a.priority - b.priority || a.id - b.id);
    return () => {
      const i = layers.indexOf(layer);
      if (i >= 0) layers.splice(i, 1);
    };
  }, [modal, priority]);
}

/** Configurable global shortcut table (action -> key). */
export const SHORTCUTS = {
  help: "F1",
  date: "F2",
  period: "Alt+F2",
  company: "F3",
  contra: "F4",
  payment: "F5",
  receipt: "F6",
  journal: "F7",
  sales: "F8",
  purchase: "F9",
  creditNote: "Ctrl+F8",
  debitNote: "Ctrl+F9",
  memorandum: "Ctrl+F10",
  stockJournal: "Alt+F7",
  companyFeatures: "F11",
  configuration: "F12",
  otherVouchers: "F10",
  accept: "Ctrl+A",
  createMaster: "Alt+C",
  cancelVoucher: "Alt+X",
  print: "Ctrl+P",
  export: "Alt+E",
  back: "Escape",
} as const;
export type Action = keyof typeof SHORTCUTS;

/** Build a KeyMap from action handlers using the shortcut table. */
export function bind(actions: Partial<Record<Action, KeyHandler>>): KeyMap {
  const m: KeyMap = {};
  for (const [a, h] of Object.entries(actions)) if (h) m[SHORTCUTS[a as Action]] = h;
  return m;
}

/** Move focus to the next/previous focusable field inside `root` (Enter-to-advance). */
export function focusNext(from: HTMLElement, back = false): boolean {
  const root = from.closest("[data-form]") ?? document.body;
  const items = Array.from(root.querySelectorAll<HTMLElement>("input:not([disabled]):not([readonly]), select:not([disabled]), textarea, button[data-field]"));
  const i = items.indexOf(from);
  const next = items[i + (back ? -1 : 1)];
  if (next) {
    next.focus();
    if (next instanceof HTMLInputElement) next.select();
    return true;
  }
  return false;
}
