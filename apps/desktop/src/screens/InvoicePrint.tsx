// Invoice preview + print. Layout only: every figure comes from the books (store::invoice_document).
// Ctrl+P opens the system print dialog (printer, or "Microsoft Print to PDF" / Save as PDF for a PDF).
import { useEffect, useState } from "react";
import { open, save } from "@tauri-apps/plugin-dialog";
import { api, errText, InvoiceDoc, PrintSettings, VoucherDoc } from "../api";
import { useApp, useActive } from "../context";
import { useKeys, SHORTCUTS } from "../keyboard";
import { Field, useFormKeys } from "../components/Form";
import { fmt, fmtQty, showDate, showRate } from "../format";

/** Alt+S on any print screen: save exactly what Ctrl+P would print as a PDF file (no print dialog). */
export async function savePdf(name: string, notify: (m: string, k?: "error") => void) {
  try {
    const path = await save({ defaultPath: `${name}.pdf`, filters: [{ name: "PDF", extensions: ["pdf"] }] });
    if (!path) return;
    await api.exportPdf(path);
    notify(`Saved ${path}`);
  } catch (e) { notify(errText(e), "error"); }
}

const PAGE: Record<PrintSettings["invoice_template"], string> = { A4: "A4", A5: "A5 landscape", Thermal: "80mm auto" };

export function InvoicePrint({ voucherId }: { voucherId: number }) {
  const app = useApp();
  const active = useActive();
  const [doc, setDoc] = useState<InvoiceDoc | null>(null);
  const [tpl, setTpl] = useState<PrintSettings["invoice_template"]>("A4");
  useEffect(() => {
    api.invoiceDocument(voucherId).then((d) => { setDoc(d); setTpl(d.settings.invoice_template); }).catch((e) => { app.notify(errText(e), "error"); app.pop(); });
  }, [voucherId]);
  useKeys({
    [SHORTCUTS.print]: () => window.print(),
    "Alt+S": () => { savePdf(`${doc?.title ?? "Invoice"} ${doc?.number ?? ""}`.trim(), app.notify); },
    "Alt+T": () => setTpl((t) => (t === "A4" ? "A5" : t === "A5" ? "Thermal" : "A4")),
  }, active);
  if (!doc) return <div className="pad">Preparing invoice…</div>;
  return (
    <div className="invoice-wrap">
      <style>{`@media print { @page { size: ${PAGE[tpl]}; margin: ${tpl === "Thermal" ? "3mm" : "10mm"}; } }`}</style>
      <p className="muted small noprint">Template: <b>{tpl}</b> (Alt+T to change) · Ctrl+P print · Alt+S save PDF · Esc back</p>
      <Sheet d={doc} tpl={tpl} />
    </div>
  );
}

export function VoucherPrint({ voucherId }: { voucherId: number }) {
  const app = useApp();
  const active = useActive();
  const [d, setD] = useState<VoucherDoc | null>(null);
  useEffect(() => {
    api.voucherDocument(voucherId).then(setD).catch((e) => { app.notify(errText(e), "error"); app.pop(); });
  }, [voucherId]);
  useKeys({ [SHORTCUTS.print]: () => window.print(), "Alt+S": () => { savePdf(`${d?.title ?? "Voucher"} ${d?.number ?? ""}`.trim(), app.notify); } }, active);
  if (!d) return <div className="pad">Preparing voucher…</div>;
  return (
    <div className="invoice-wrap">
      <style>{`@media print { @page { size: A5 landscape; margin: 10mm; } }`}</style>
      <p className="muted small noprint">Ctrl+P print · Alt+S save PDF · Esc back</p>
      <div className="invoice a5">
        {d.cancelled && <div className="inv-cancelled">CANCELLED</div>}
        <header className="inv-head">
          {d.settings.logo && <img src={d.settings.logo} alt="" className="inv-logo" />}
          <div><h1>{d.company_name}</h1><div className="pre">{d.company_address}</div>{d.company_gstin && <div>GSTIN: {d.company_gstin}</div>}</div>
        </header>
        <h2 className="inv-title">{d.title}</h2>
        <div className="inv-meta">
          <div><b>No:</b> {d.number}</div><div><b>Date:</b> {showDate(d.date)}</div>
          {d.reference && <div><b>Ref:</b> {d.reference}</div>}
        </div>
        <table className="inv-lines">
          <thead><tr><th className="l">Particulars</th><th className="r">Debit</th><th className="r">Credit</th></tr></thead>
          <tbody>{d.lines.map((l, i) => (
            <tr key={i}><td className="l">{l.ledger}</td><td className="r">{l.debit ? fmt(l.debit) : ""}</td><td className="r">{l.credit ? fmt(l.credit) : ""}</td></tr>
          ))}</tbody>
        </table>
        <div className="inv-totals"><div className="grand"><span>Total</span><span>₹ {fmt(d.total)}</span></div></div>
        <div className="inv-words"><b>Amount in words:</b> {d.words}</div>
        {d.narration && <div className="inv-note"><b>Narration:</b> {d.narration}</div>}
        <footer className="inv-foot"><span className="inv-sign">Authorised signatory</span></footer>
      </div>
    </div>
  );
}

function Sheet({ d, tpl }: { d: InvoiceDoc; tpl: PrintSettings["invoice_template"] }) {
  const thermal = tpl === "Thermal";
  const igst = d.slabs.some((s) => s.igst !== 0);
  const showHsn = !thermal && d.lines.some((l) => l.hsn);
  return (
    <div className={`invoice ${tpl.toLowerCase()}`}>
      {d.cancelled && <div className="inv-cancelled">CANCELLED</div>}
      <header className="inv-head">
        {d.settings.logo && <img src={d.settings.logo} alt="" className="inv-logo" />}
        <div>
          <h1>{d.company_name}</h1>
          <div className="pre">{d.company_address}</div>
          {d.company_gstin && <div>GSTIN: {d.company_gstin}</div>}
          {(d.company_phone || d.company_email) && <div>{[d.company_phone, d.company_email].filter(Boolean).join(" · ")}</div>}
        </div>
      </header>
      <h2 className="inv-title">{d.title}{d.reverse_charge ? " (Reverse charge)" : ""}</h2>
      <div className="inv-meta">
        <div><b>No:</b> {d.number}</div>
        <div><b>Date:</b> {showDate(d.date)}</div>
        {d.reference && <div><b>Ref:</b> {d.reference}</div>}
        {d.place_of_supply && <div><b>Place of supply:</b> {d.place_of_supply}</div>}
        {d.dispatch && ([["delivery_note", "Delivery note"], ["dispatch_doc", "Dispatch doc"], ["dispatch_through", "Dispatched through"], ["destination", "Destination"], ["vehicle_no", "Vehicle no."], ["order_no", "Order no."], ["terms", "Terms of delivery"]] as const)
          .filter(([k]) => d.dispatch![k]).map(([k, label]) => <div key={k}><b>{label}:</b> {d.dispatch![k]}</div>)}
      </div>
      {d.party && (
        <div className="inv-party">
          <b>{d.title.startsWith("PURCHASE") ? "Supplier" : "Bill to"}:</b> {d.party.name}
          <div className="pre">{d.party.address}</div>
          {d.party.gstin && <div>GSTIN: {d.party.gstin}</div>}
        </div>
      )}
      <table className="inv-lines">
        <thead><tr><th>#</th><th className="l">Description</th>{showHsn && <th>HSN/SAC</th>}<th className="r">Qty</th>{!thermal && <th className="r">Rate</th>}{!thermal && <th className="r">GST%</th>}<th className="r">Amount</th></tr></thead>
        <tbody>{d.lines.map((l, i) => (
          <tr key={i}><td>{i + 1}</td><td className="l">{l.description}</td>{showHsn && <td>{l.hsn}</td>}
            <td className="r">{l.qty ? fmtQty(l.qty, l.unit) : ""}</td>{!thermal && <td className="r">{l.rate ? fmt(l.rate) : ""}</td>}{!thermal && <td className="r">{showRate(l.gst_rate_bp)}</td>}
            <td className="r">{fmt(l.amount)}</td></tr>
        ))}</tbody>
      </table>
      {d.slabs.length > 0 && (
        <table className="inv-tax">
          <thead><tr><th className="l">GST %</th><th className="r">Taxable</th>{igst ? <th className="r">IGST</th> : <><th className="r">CGST</th><th className="r">SGST</th></>}{d.slabs.some((s) => s.cess) && <th className="r">Cess</th>}</tr></thead>
          <tbody>{d.slabs.map((s) => (
            <tr key={s.rate_bp}><td className="l">{showRate(s.rate_bp)}</td><td className="r">{fmt(s.taxable)}</td>
              {igst ? <td className="r">{fmt(s.igst)}</td> : <><td className="r">{fmt(s.cgst)}</td><td className="r">{fmt(s.sgst)}</td></>}
              {d.slabs.some((x) => x.cess) && <td className="r">{fmt(s.cess)}</td>}</tr>
          ))}</tbody>
        </table>
      )}
      <div className="inv-totals">
        <div><span>Taxable value</span><span>{fmt(d.taxable)}</span></div>
        <div><span>Tax</span><span>{fmt(d.tax)}</span></div>
        {d.other !== 0 && <div><span>Round off / other</span><span>{fmt(d.other)}</span></div>}
        <div className="grand"><span>Total</span><span>₹ {fmt(d.total)}</span></div>
      </div>
      <div className="inv-words"><b>Amount in words:</b> {d.words}</div>
      {d.narration && <div className="inv-note">{d.narration}</div>}
      {d.settings.bank_details && <div className="inv-note pre"><b>Bank details</b>{"\n"}{d.settings.bank_details}</div>}
      {d.settings.invoice_terms && <div className="inv-note pre"><b>Terms &amp; conditions</b>{"\n"}{d.settings.invoice_terms}</div>}
      <footer className="inv-foot">{d.settings.invoice_footer || "This is a computer generated invoice."}<span className="inv-sign">For {d.company_name}</span></footer>
    </div>
  );
}

export function PrintSettingsForm() {
  const app = useApp();
  const [s, setS] = useState<PrintSettings | null>(null);
  useEffect(() => { api.printSettings().then(setS).catch((e) => app.notify(errText(e), "error")); }, []);
  if (!s) return <div className="pad">Loading…</div>;
  const set = (p: Partial<PrintSettings>) => setS({ ...s, ...p });
  const pickLogo = async () => {
    const f = await open({ multiple: false, filters: [{ name: "Logo (PNG/JPEG)", extensions: ["png", "jpg", "jpeg"] }] });
    if (!f || Array.isArray(f)) return;
    try { set({ logo: await api.readLogo(f) }); } catch (e) { app.notify(errText(e), "error"); }
  };
  const save = async () => {
    try { await api.savePrintSettings(s); app.notify("Print settings saved"); app.pop(); } catch (e) { app.notify(errText(e), "error"); }
  };
  return <PrintSettingsView s={s} set={set} pickLogo={pickLogo} save={save} />;
}

function PrintSettingsView({ s, set, pickLogo, save }: { s: PrintSettings; set: (p: Partial<PrintSettings>) => void; pickLogo: () => void; save: () => void }) {
  useFormKeys(save);
  return (
    <div className="form" data-form>
      <h2 className="form-title">Invoice Print Settings</h2>
      <Field label="Default template"><select autoFocus value={s.invoice_template} onChange={(e) => set({ invoice_template: e.target.value as PrintSettings["invoice_template"] })}><option value="A4">A4</option><option value="A5">A5 (landscape)</option><option value="Thermal">Thermal 80 mm</option></select></Field>
      <Field label="Logo" hint="PNG or JPEG under ~300 KB">
        <span>{s.logo ? <img src={s.logo} alt="" style={{ height: 40, verticalAlign: "middle" }} /> : "none"} <button type="button" onClick={pickLogo}>Choose…</button> {s.logo && <button type="button" onClick={() => set({ logo: "" })}>Remove</button>}</span>
      </Field>
      <Field label="Bank details"><textarea rows={3} value={s.bank_details} onChange={(e) => set({ bank_details: e.target.value })} /></Field>
      <Field label="Terms & conditions"><textarea rows={3} value={s.invoice_terms} onChange={(e) => set({ invoice_terms: e.target.value })} /></Field>
      <Field label="Footer"><input value={s.invoice_footer} onChange={(e) => set({ invoice_footer: e.target.value })} /></Field>
      <p className="muted small">Ctrl+A accept · Esc quit</p>
    </div>
  );
}
