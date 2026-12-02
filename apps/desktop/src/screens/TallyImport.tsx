// Tally migration wizard: source selection -> discovery -> dry run -> import -> reconciliation.
// Source data is only read. Tally's company data files are proprietary and are never
// parsed or modified; data comes from Tally's own XML export.
import { useEffect, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { api, errText, ImportPlan, ImportReport, Installation } from "../api";
import { useApp, useActive } from "../context";
import { Menu } from "../components/Menu";
import { useKeys, SHORTCUTS } from "../keyboard";
import { fmt, fmtQty } from "../format";
import type { StockMismatch } from "../api";
import { CompanyForm } from "./CompanyForm";

const HOW_TO_EXPORT = (
  <div className="howto">
    <h3>How to export from Tally</h3>
    <ol>
      <li>Open the company in Tally (Tally.ERP 9 or TallyPrime).</li>
      <li>Export <b>masters</b> first: open <i>List of Accounts</i> (Chart of Accounts), choose <i>Export</i>, format <b>XML (Data Interchange)</b>, include all masters — accounting <i>and</i> inventory (units, stock groups, godowns, stock items).</li>
      <li>Export <b>transactions</b>: open the <i>Day Book</i> for the full period you want (change the period first), choose <i>Export</i>, format <b>XML</b>.</li>
      <li>Select the exported files (or their folder) here. Masters and vouchers can be selected together.</li>
    </ol>
    <p className="muted small">Menu names differ slightly between Tally releases. Only XML exports are supported today; JSON exports and direct XML-port integration with a running Tally are on the roadmap. Include closing balances in the export (the default) so the import can be reconciled.</p>
  </div>
);

type Step = { kind: "source" } | { kind: "found"; installs: Installation[]; note?: string } | { kind: "plan"; plan: ImportPlan; paths: string[] } | { kind: "report"; report: ImportReport };

export function TallyImport({ preselected }: { preselected?: string[] }) {
  const app = useApp();
  const active = useActive();
  const [step, setStep] = useState<Step>({ kind: "source" });
  const [busy, setBusy] = useState("");

  useEffect(() => { if (preselected?.length) stage(preselected); }, []);

  const stage = async (paths: string[]) => {
    if (!paths.length) return;
    if (!app.company) {
      if (await app.confirm("Data is imported into a Techomato company. Create the company now?")) {
        app.push(<CompanyForm mode="create" then={() => app.push(<TallyImport preselected={paths} />, "Tally Migration")} />, "Company Creation");
      }
      return;
    }
    setBusy("Reading export files (read-only) and validating…");
    try {
      setStep({ kind: "plan", plan: await api.stageTallyImport(paths), paths });
    } catch (e) {
      app.notify(errText(e), "error");
    } finally { setBusy(""); }
  };

  const commit = async () => {
    if (step.kind !== "plan") return;
    if (!(await app.confirm(`Import ${step.plan.vouchers_valid} vouchers and ${step.plan.ledgers_new} ledgers into ${app.company?.name}? A backup is taken first.`))) return;
    setBusy("Importing…");
    try {
      const report = await api.commitTallyImport();
      await app.reload();
      setStep({ kind: "report", report });
    } catch (e) {
      app.notify(errText(e), "error");
    } finally { setBusy(""); }
  };

  useKeys(step.kind === "plan" ? { [SHORTCUTS.accept]: () => { commit(); } } : {}, active && step.kind === "plan");

  const pickFiles = async () => {
    const r = await open({ multiple: true, filters: [{ name: "Tally XML export", extensions: ["xml"] }] });
    if (r) stage(Array.isArray(r) ? r : [r]);
  };
  const pickFolder = async (mode: "exports" | "install" | "data") => {
    const dir = await open({ directory: true });
    if (!dir || Array.isArray(dir)) return;
    if (mode === "exports") return stage([dir]);
    const f = await api.inspectTallyFolder(dir);
    if (mode === "install" && !f.installation) {
      return setStep({ kind: "found", installs: [], note: `No Tally program was found in ${dir}. Choose the folder that contains tally.exe (the application folder), or choose the company data folder instead.` });
    }
    const inst = f.installation ?? { path: dir, product: "Company data folder", data_dirs: [dir], companies: f.companies, exports: f.exports };
    setStep({ kind: "found", installs: [inst], note: mode === "data" && !f.companies.length ? `No Tally company folders (numbered, e.g. 10000) were found in ${dir}.` : undefined });
  };

  if (busy) return <div className="pad">{busy}</div>;

  if (step.kind === "source") {
    return (
      <div className="split">
        <div className="panel info">
          <h2>Migrate from Tally</h2>
          <p>Choose where your Tally data is. Nothing in your Tally installation or data folders is changed.</p>
          {HOW_TO_EXPORT}
        </div>
        <Menu title="Source" items={[
          { label: "Detect Tally installations", hotkey: "D", onSelect: async () => { setBusy("Scanning for Tally…"); const i = await api.detectTally(); setBusy(""); setStep({ kind: "found", installs: i, note: i.length ? undefined : "No Tally installation was found in the usual locations. Browse to it, or select exported files." }); } },
          { label: "Browse Tally application folder", hotkey: "A", onSelect: () => pickFolder("install") },
          { label: "Browse Tally company data folder", hotkey: "F", onSelect: () => pickFolder("data") },
          { label: "Select exported XML files", hotkey: "X", onSelect: pickFiles },
          { label: "Select folder of exported files", hotkey: "E", onSelect: () => pickFolder("exports") },
          ...(!app.company ? [{ label: "Skip — create a new company without importing", hotkey: "N", onSelect: () => app.push(<CompanyForm mode="create" />, "Company Creation") }] : []),
        ]} />
      </div>
    );
  }

  if (step.kind === "found") {
    return (
      <div className="report">
        <h2 className="report-title">Tally sources found</h2>
        {step.note && <p className="warn">{step.note}</p>}
        {step.installs.map((i) => (
          <div key={i.path} className="card">
            <div><b>{i.product}</b> — {i.path}</div>
            <div className="small">Data folders: {i.data_dirs.join(", ") || "none found"}</div>
            <div className="small">Company folders: {i.companies.length ? i.companies.join(", ") : "none found"}</div>
            {i.exports.length > 0 ? (
              <div className="small">Exported XML files: {i.exports.length} <button onClick={() => stage(i.exports)}>Use these exports</button></div>
            ) : (
              <div className="small muted">No exported XML files here. Tally's company files are a proprietary format and are not read directly — export to XML from Tally (see below), then select the files.</div>
            )}
          </div>
        ))}
        {HOW_TO_EXPORT}
        <p className="muted small">Esc to go back · <button onClick={pickFiles}>Select exported XML files</button></p>
      </div>
    );
  }

  if (step.kind === "plan") {
    const p = step.plan;
    return (
      <div className="report">
        <h2 className="report-title">Migration preview (dry run) <span className="muted">nothing has been written yet</span></h2>
        <table className="grid compact">
          <tbody>
            <tr><td>Financial years</td><td>{p.financial_years.join(", ") || "—"}</td></tr>
            <tr><td>Groups</td><td>{p.groups_new} new, {p.groups_existing} already present</td></tr>
            <tr><td>Ledgers</td><td>{p.ledgers_new} new, {p.ledgers_existing} already present</td></tr>
            <tr><td>Vouchers</td><td>{p.vouchers_valid} to import, {p.vouchers_duplicate} duplicates skipped, {p.vouchers_skipped_cancelled} cancelled skipped</td></tr>
            <tr><td>New voucher types</td><td>{p.voucher_types_new.join(", ") || "none"}</td></tr>
            <tr><td>Parties with GSTIN</td><td>{p.gst_parties}</td></tr>
            <tr><td>Inventory masters</td><td>{p.items_new} stock items new ({p.items_existing} already present), {p.stock_groups_new} stock groups, {p.units_new} units, {p.godowns_new} godowns</td></tr>
            <tr><td>Item lines in vouchers</td><td>{p.stock_lines}</td></tr>
            <tr><td>Not imported (unsupported)</td><td>{p.unsupported.map(([k, n]) => `${k} × ${n}`).join(", ") || "none"}</td></tr>
            <tr><td>Validation errors</td><td className={p.errors.length ? "neg" : ""}>{p.errors.length}</td></tr>
          </tbody>
        </table>
        {p.errors.length > 0 && <details open><summary>Errors (these records will be skipped)</summary><ul className="small">{p.errors.slice(0, 300).map((e, i) => <li key={i}>{e}</li>)}</ul></details>}
        {p.warnings.length > 0 && <details><summary>Warnings ({p.warnings.length})</summary><ul className="small">{p.warnings.slice(0, 300).map((e, i) => <li key={i}>{e}</li>)}</ul></details>}
        <p><button onClick={commit}>Import (Ctrl+A)</button> <span className="muted small">Esc to cancel. Payroll, batches/expiry and other unsupported data is listed above and not imported.</span></p>
      </div>
    );
  }

  const r = step.report;
  return (
    <div className="report">
      <h2 className="report-title">Migration report</h2>
      <p className={r.status === "reconciled" ? "ok" : "warn"}><b>{r.status === "reconciled" ? "Reconciled" : r.status === "unverified" ? "Imported — not verified" : "Imported with discrepancies"}</b>: {r.message}</p>
      <table className="grid compact"><tbody>
        <tr><td>Vouchers imported</td><td>{r.vouchers_imported}</td></tr>
        <tr><td>Ledger balances verified</td><td>{r.ledgers_verified}</td></tr>
        <tr><td>Stock items verified</td><td>{r.items_verified}</td></tr>
        <tr><td>Records skipped with errors</td><td>{r.plan.errors.length}</td></tr>
      </tbody></table>
      {r.mismatches.length > 0 && (
        <table className="grid compact">
          <thead><tr><th>Ledger</th><th className="num">Tally closing</th><th className="num">Techomato closing</th></tr></thead>
          <tbody>{r.mismatches.map((m) => <tr key={m.ledger}><td>{m.ledger}</td><td className="num">{fmt(m.source_closing)}</td><td className="num">{fmt(m.imported_closing)}</td></tr>)}</tbody>
        </table>
      )}
      {r.stock_mismatches.length > 0 && <StockTable title="Stock quantity mismatches" rows={r.stock_mismatches} />}
      {r.value_differences.length > 0 && <StockTable title="Stock value differences (quantity matches — check costing method)" rows={r.value_differences} />}
      <p className="muted small">Compare the Trial Balance and Stock Summary with Tally for the same period before relying on these books. Imported item vouchers carry no GST breakup, so they don't appear in GST returns; record GST periods after migration in Techomato. Esc to return.</p>
    </div>
  );
}

function StockTable({ title, rows }: { title: string; rows: StockMismatch[] }) {
  return (
    <table className="grid compact">
      <thead><tr><th>{title}</th><th className="num">Tally qty</th><th className="num">Techomato qty</th><th className="num">Tally value</th><th className="num">Techomato value</th></tr></thead>
      <tbody>{rows.map((m) => (
        <tr key={m.item}><td>{m.item}</td><td className="num">{fmtQty(m.source_qty)}</td><td className="num">{fmtQty(m.imported_qty)}</td>
          <td className="num">{m.source_value === null ? "" : fmt(m.source_value)}</td><td className="num">{fmt(m.imported_value)}</td></tr>
      ))}</tbody>
    </table>
  );
}
