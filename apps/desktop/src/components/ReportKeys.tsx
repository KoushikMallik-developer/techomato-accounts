// Shared report actions: Alt+E export CSV, Ctrl+P print (browser print → printer or PDF).
import { save } from "@tauri-apps/plugin-dialog";
import { api, errText } from "../api";
import { useActive, useApp } from "../context";
import { SHORTCUTS, useKeys } from "../keyboard";
import { toCsv } from "../format";

export function useReportKeys(name: string, csv: () => (string | number)[][], extra: Record<string, () => void> = {}) {
  const app = useApp();
  const active = useActive();
  useKeys({
    [SHORTCUTS.export]: () => { exportCsv(); },
    [SHORTCUTS.print]: () => window.print(),
    ...extra,
  }, active);
  const exportCsv = async () => {
    try {
      const path = await save({ defaultPath: `${name}.csv`, filters: [{ name: "CSV (opens in Excel)", extensions: ["csv"] }] });
      if (!path) return;
      // BOM so Excel detects UTF-8 (₹ and Indian names).
      await api.writeTextFile(path, "\uFEFF" + toCsv(csv()));
      app.notify(`Exported to ${path}`);
    } catch (e) { app.notify(errText(e), "error"); }
  };
}

export const ReportHint = ({ more }: { more?: string }) => (
  <p className="muted small noprint">Enter drill down · Alt+E export CSV · Ctrl+P print/PDF · Alt+F2 period{more ? ` · ${more}` : ""} · Esc back</p>
);

/** Paise as plain decimal for CSV (no grouping). */
export const csvAmt = (p: number) => (p / 100).toFixed(2);
