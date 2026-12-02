// HSN/SAC rate master: rates with effective dates. Invoices use the longest matching
// HSN prefix whose effective date is on or before the invoice date.
import { useEffect, useState } from "react";
import { api, errText, GstRate } from "../api";
import { useApp, useActive } from "../context";
import { Table } from "../components/Table";
import { Field, useFormKeys } from "../components/Form";
import { parseDate, parseRate, showDate, showRate } from "../format";
import { useReportKeys, ReportHint } from "../components/ReportKeys";

export function GstRateList() {
  const app = useApp();
  const active = useActive();
  const [rows, setRows] = useState<GstRate[]>([]);
  const load = () => api.gstRates().then(setRows).catch((e) => app.notify(errText(e), "error"));
  useEffect(() => { if (active) load(); }, [active]);
  useReportKeys("GST Rates", () => [["HSN/SAC", "Description", "Rate %", "Cess %", "Effective from"], ...rows.map((r) => [r.hsn, r.description, showRate(r.rate_bp), showRate(r.cess_bp), r.effective_from])]);
  return (
    <div className="report">
      <h2 className="report-title">GST Rates (HSN/SAC) <span className="muted">{rows.length} entries</span></h2>
      <Table rows={rows} cols={[
        { head: "HSN/SAC", cell: (r) => r.hsn, width: "120px" },
        { head: "Description", cell: (r) => r.description },
        { head: "GST %", cell: (r) => showRate(r.rate_bp), num: true, width: "80px" },
        { head: "Cess %", cell: (r) => (r.cess_bp ? showRate(r.cess_bp) : ""), num: true, width: "80px" },
        { head: "Effective from", cell: (r) => showDate(r.effective_from), width: "130px" },
      ]}
        onEnter={(r) => app.push(<GstRateForm rate={r} />, "GST Rate Alteration")}
        extraKeys={(r) => ({
          "Alt+C": () => app.push(<GstRateForm />, "GST Rate Creation"),
          "Alt+D": () => {
            if (!r?.id) return;
            app.confirm(`Delete the ${showRate(r.rate_bp)}% rate for ${r.hsn} from ${showDate(r.effective_from)}?`).then((ok) => {
              if (ok) api.deleteGstRate(r.id!).then(load).catch((e) => app.notify(errText(e), "error"));
            });
          },
        })}
        empty="No rates yet — press Alt+C to add one" />
      <p className="muted small">A rate change is a new row with its effective date; keep old rows so past invoices stay correct. The most specific HSN prefix wins.</p>
      <ReportHint more="Alt+C add · Alt+D delete" />
    </div>
  );
}

export function GstRateForm({ rate }: { rate?: GstRate }) {
  const app = useApp();
  const [hsn, setHsn] = useState(rate?.hsn ?? "");
  const [description, setDescription] = useState(rate?.description ?? "");
  const [gst, setGst] = useState(rate ? showRate(rate.rate_bp) : "");
  const [cess, setCess] = useState(rate?.cess_bp ? showRate(rate.cess_bp) : "");
  const [from, setFrom] = useState(rate ? showDate(rate.effective_from) : showDate(app.vDate));
  const save = async () => {
    const r = parseRate(gst), c = parseRate(cess || "0"), d = parseDate(from);
    if (r === null || c === null || !d) return app.notify("Check rate, cess and effective date", "error");
    try {
      await api.saveGstRate({ id: rate?.id ?? null, hsn: hsn.trim(), description, rate_bp: r, cess_bp: c, effective_from: d });
      app.notify(`Rate for ${hsn} saved`);
      app.pop();
    } catch (e) { app.notify(errText(e), "error"); }
  };
  useFormKeys(save);
  return (
    <div className="form narrow" data-form>
      <h2 className="form-title">GST Rate {rate ? "Alteration" : "Creation"}</h2>
      <Field label="HSN/SAC" hint="2–8 digits; a prefix such as 84 covers all of chapter 84"><input autoFocus value={hsn} onChange={(e) => setHsn(e.target.value.replace(/\D/g, ""))} maxLength={8} /></Field>
      <Field label="Description"><input value={description} onChange={(e) => setDescription(e.target.value)} /></Field>
      <Field label="GST rate %"><input className="num" value={gst} onChange={(e) => setGst(e.target.value)} /></Field>
      <Field label="Cess %"><input className="num" value={cess} onChange={(e) => setCess(e.target.value)} /></Field>
      <Field label="Effective from"><input value={from} onChange={(e) => setFrom(e.target.value)} /></Field>
      <p className="muted small">Ctrl+A accept · Esc quit</p>
    </div>
  );
}
