// GST returns: GSTR-1 sections (with JSON export) and GSTR-3B tables with ITC utilisation.
import { useEffect, useState } from "react";
import { save } from "@tauri-apps/plugin-dialog";
import { api, errText, B2csRow, GstRow, Gstr1 as G1, Gstr3b as G3, HsnRow, NilRow, TaxSplit, TaxTotals } from "../api";
import { useApp, useActive } from "../context";
import { Menu } from "../components/Menu";
import { Table, Col } from "../components/Table";
import { fmt, fmtQty, showDate, showRate } from "../format";
import { VoucherEntry } from "./VoucherEntry";
import { useReportKeys, ReportHint, csvAmt } from "../components/ReportKeys";

const NOTICE = "Working report for review. Not certified: verify with a qualified GST professional before filing.";

export function GstMenu() {
  const app = useApp();
  return (
    <div className="split">
      <div className="panel info"><h2>GST Reports</h2><p className="muted">{NOTICE}</p>
        <p className="muted small">Set the period to the tax month (Alt+F2) before exporting GSTR-1 JSON.</p></div>
      <Menu title="GST Reports" items={[
        { label: "GSTR-1 (outward supplies)", hotkey: "1", onSelect: () => app.push(<Gstr1 />, "GSTR-1") },
        { label: "GSTR-3B (summary return)", hotkey: "3", onSelect: () => app.push(<Gstr3b />, "GSTR-3B") },
      ]} />
    </div>
  );
}

const SECTIONS = [
  ["b2b", "B2B"], ["b2cl", "B2C Large"], ["b2cs", "B2C Small"], ["exp", "Exports"],
  ["notes", "Credit notes"], ["nil", "Nil/Exempt"], ["hsn", "HSN"],
] as const;
type Section = (typeof SECTIONS)[number][0];

const invoiceCols = (withParty: boolean): Col<GstRow>[] => [
  { head: "Date", cell: (r) => showDate(r.date), width: "100px" },
  { head: "No.", cell: (r) => r.number, width: "80px" },
  ...(withParty ? [
    { head: "Party", cell: (r: GstRow) => <>{r.party}{r.reverse_charge && <span className="tag small"> RCM</span>}</> },
    { head: "GSTIN", cell: (r: GstRow) => r.gstin, width: "150px" },
  ] : []),
  { head: "POS", cell: (r) => r.place_of_supply, width: "50px" },
  { head: "Type", cell: (r) => r.supply_kind === "Regular" ? "" : r.supply_kind.replace("With", " with ").replace("Lut", " LUT"), width: "110px" },
  { head: "Inv. value", cell: (r) => fmt(r.invoice_value), num: true },
  { head: "Rate %", cell: (r) => showRate(r.rate_bp), num: true, width: "60px" },
  { head: "Taxable", cell: (r) => fmt(r.taxable), num: true },
  { head: "IGST", cell: (r) => fmt(r.igst, true), num: true },
  { head: "CGST", cell: (r) => fmt(r.cgst, true), num: true },
  { head: "SGST", cell: (r) => fmt(r.sgst, true), num: true },
];

function Gstr1() {
  const app = useApp();
  const active = useActive();
  const [data, setData] = useState<G1 | null>(null);
  const [tab, setTab] = useState<Section>("b2b");
  useEffect(() => { if (active) api.gstr1(app.period.from, app.period.to).then(setData).catch((e) => app.notify(errText(e), "error")); }, [active, app.period]);

  const exportJson = async () => {
    try {
      const { json, warnings } = await api.gstr1Json(app.period.from, app.period.to);
      const path = await save({ defaultPath: `GSTR1_${app.period.to.slice(5, 7)}${app.period.to.slice(0, 4)}.json`, filters: [{ name: "GSTR-1 JSON", extensions: ["json"] }] });
      if (!path) return;
      await api.writeTextFile(path, json);
      const extra = warnings.length ? ` — ${warnings.length} warning(s): ${warnings.join("; ")}` : "";
      app.notify(`Saved ${path}. Validate it in the GST Offline Tool before uploading${extra}`, warnings.length ? "error" : "ok");
    } catch (e) { app.notify(errText(e), "error"); }
  };

  const keys: Record<string, () => void> = { "Alt+J": () => { exportJson(); } };
  SECTIONS.forEach(([s], i) => { keys[String(i + 1)] = () => setTab(s); });
  const rows: GstRow[] = data && (tab === "b2b" || tab === "b2cl" || tab === "exp" || tab === "notes") ? data[tab] : [];
  useReportKeys(`GSTR-1 ${tab}`, () => {
    if (!data) return [];
    if (tab === "b2cs") return [["POS", "Inter-state", "Rate", "Taxable", "IGST", "CGST", "SGST", "Cess"], ...data.b2cs.map((r) => [r.place_of_supply, r.inter_state ? "Y" : "N", showRate(r.rate_bp), csvAmt(r.totals.taxable), csvAmt(r.totals.igst), csvAmt(r.totals.cgst), csvAmt(r.totals.sgst), csvAmt(r.totals.cess)])];
    if (tab === "nil") return [["Description", "Exempt", "Nil rated", "Non-GST"], ...data.nil.map((r) => [r.description, csvAmt(r.exempt), csvAmt(r.nil_rated), csvAmt(r.non_gst)])];
    if (tab === "hsn") return [["HSN", "UQC", "Qty", "Rate", "Taxable", "IGST", "CGST", "SGST", "Cess"], ...data.hsn.map((r) => [r.hsn, r.unit, r.qty / 1000, showRate(r.rate_bp), csvAmt(r.taxable), csvAmt(r.igst), csvAmt(r.cgst), csvAmt(r.sgst), csvAmt(r.cess)])];
    return [["Date", "No.", "Party", "GSTIN", "POS", "RCM", "Type", "Invoice value", "Rate", "Taxable", "IGST", "CGST", "SGST", "Cess"],
      ...rows.map((r) => [r.date, r.number, r.party, r.gstin, r.place_of_supply, r.reverse_charge ? "Y" : "N", r.supply_kind, csvAmt(r.invoice_value), showRate(r.rate_bp), csvAmt(r.taxable), csvAmt(r.igst), csvAmt(r.cgst), csvAmt(r.sgst), csvAmt(r.cess)])];
  }, keys);

  const sum = <T,>(xs: T[], f: (x: T) => number) => fmt(xs.reduce((s, x) => s + f(x), 0));
  return (
    <div className="report">
      <h2 className="report-title">GSTR-1 <span className="muted">{showDate(app.period.from)} to {showDate(app.period.to)}</span></h2>
      <div className="tabs noprint">
        {SECTIONS.map(([s, label], i) => (
          <button key={s} className={tab === s ? "on" : ""} onClick={() => setTab(s)}>
            {i + 1}. {label}{data ? ` (${(data[s] as unknown[]).length})` : ""}
          </button>
        ))}
      </div>
      {!data ? <div className="pad muted">Loading…</div> : tab === "b2cs" ? (
        <Table<B2csRow> rows={data.b2cs} cols={[
          { head: "Place of supply", cell: (r) => r.place_of_supply },
          { head: "Supply", cell: (r) => (r.inter_state ? "Inter-state" : "Intra-state") },
          { head: "Rate %", cell: (r) => showRate(r.rate_bp), num: true },
          { head: "Taxable", cell: (r) => fmt(r.totals.taxable), num: true },
          { head: "IGST", cell: (r) => fmt(r.totals.igst, true), num: true },
          { head: "CGST", cell: (r) => fmt(r.totals.cgst, true), num: true },
          { head: "SGST", cell: (r) => fmt(r.totals.sgst, true), num: true },
        ]} foot={["Total", "", "", sum(data.b2cs, (r) => r.totals.taxable), sum(data.b2cs, (r) => r.totals.igst), sum(data.b2cs, (r) => r.totals.cgst), sum(data.b2cs, (r) => r.totals.sgst)]} />
      ) : tab === "nil" ? (
        <Table<NilRow> rows={data.nil} cols={[
          { head: "Description", cell: (r) => r.description },
          { head: "Exempt", cell: (r) => fmt(r.exempt, true), num: true },
          { head: "Nil rated", cell: (r) => fmt(r.nil_rated, true), num: true },
          { head: "Non-GST", cell: (r) => fmt(r.non_gst, true), num: true },
        ]} empty="No nil-rated, exempt or non-GST supplies" />
      ) : tab === "hsn" ? (
        <Table<HsnRow> rows={data.hsn} cols={[
          { head: "HSN/SAC", cell: (r) => r.hsn || <i>No HSN (accounting invoice)</i> },
          { head: "UQC", cell: (r) => r.unit, width: "70px" },
          { head: "Quantity", cell: (r) => (r.unit ? fmtQty(r.qty) : ""), num: true },
          { head: "Rate %", cell: (r) => showRate(r.rate_bp), num: true, width: "70px" },
          { head: "Taxable", cell: (r) => fmt(r.taxable), num: true },
          { head: "IGST", cell: (r) => fmt(r.igst, true), num: true },
          { head: "CGST", cell: (r) => fmt(r.cgst, true), num: true },
          { head: "SGST", cell: (r) => fmt(r.sgst, true), num: true },
        ]} foot={["Total", "", "", "", sum(data.hsn, (r) => r.taxable), sum(data.hsn, (r) => r.igst), sum(data.hsn, (r) => r.cgst), sum(data.hsn, (r) => r.sgst)]} />
      ) : (
        <Table<GstRow> rows={rows} cols={invoiceCols(tab !== "b2cl" && tab !== "exp")}
          onEnter={(r) => app.push(<VoucherEntry typeId={0} voucherId={r.voucher_id} />, "Voucher Alteration")}
          foot={[...(tab !== "b2cl" && tab !== "exp" ? ["Total", "", "", ""] : ["Total", ""]), "", "", "", "", sum(rows, (r) => r.taxable), sum(rows, (r) => r.igst), sum(rows, (r) => r.cgst), sum(rows, (r) => r.sgst)]} />
      )}
      <p className="warn small">{NOTICE} The JSON follows the GST offline-tool layout; GSTN publishes no official schema, so validate the file in the Offline Tool before upload.</p>
      <ReportHint more="1–7 sections · Alt+J export GSTR-1 JSON" />
    </div>
  );
}

type Line3b = { label: string; t?: TaxTotals; value?: number; heading?: boolean };

function Gstr3b() {
  const app = useApp();
  const active = useActive();
  const [d, setD] = useState<G3 | null>(null);
  useEffect(() => { if (active) api.gstr3b(app.period.from, app.period.to).then(setD).catch((e) => app.notify(errText(e), "error")); }, [active, app.period]);
  const split = (s: TaxSplit): TaxTotals => ({ taxable: 0, ...s });
  const lines: Line3b[] = !d ? [] : [
    { label: "3.1 Outward and reverse-charge inward supplies", heading: true },
    { label: "(a) Outward taxable supplies (other than zero, nil, exempt)", t: d.outward_taxable },
    { label: "(b) Outward zero-rated supplies", t: d.outward_zero_rated },
    { label: "(c) Other outward supplies (nil rated, exempted)", value: d.outward_nil_exempt },
    { label: "(d) Inward supplies liable to reverse charge", t: d.inward_reverse_charge },
    { label: "(e) Non-GST outward supplies", value: d.outward_non_gst },
    ...(d.outward_reverse_charge.taxable ? [{ label: "Outward supplies on which recipient pays tax (info)", t: d.outward_reverse_charge }] : []),
    { label: "4 Eligible ITC", heading: true },
    { label: "(A)(3) Inward supplies liable to reverse charge", t: d.itc_reverse_charge },
    { label: "(A)(5) All other ITC", t: d.itc_other },
    ...(d.itc_reversed.igst || d.itc_reversed.cgst || d.itc_reversed.sgst || d.itc_reversed.cess ? [{ label: "(B)(2) ITC reversed - Rules 42/43", t: d.itc_reversed }] : []),
    { label: "(C) Net ITC available", t: d.itc_net },
    ...(d.itc_blocked.taxable || d.itc_blocked.igst || d.itc_blocked.cgst || d.itc_blocked.sgst ? [{ label: "(D)(1) Ineligible ITC - Section 17(5)", t: d.itc_blocked }] : []),
    { label: "5 Exempt, nil and non-GST inward supplies", heading: true },
    { label: "Exempt/nil — inter-state", value: d.inward_exempt_inter },
    { label: "Exempt/nil — intra-state", value: d.inward_exempt_intra },
    { label: "Non-GST — inter-state", value: d.inward_non_gst_inter },
    { label: "Non-GST — intra-state", value: d.inward_non_gst_intra },
    { label: "6.1 Payment of tax", heading: true },
    { label: "Paid through IGST credit", t: split(d.payment.from_igst) },
    { label: "Paid through CGST credit", t: split(d.payment.from_cgst) },
    { label: "Paid through SGST/UTGST credit", t: split(d.payment.from_sgst) },
    { label: "Paid through cess credit", t: split(d.payment.from_cess) },
    { label: "Payable in cash (forward charge)", t: split(d.payment.cash) },
    { label: "Payable in cash (reverse charge)", t: split(d.reverse_charge_cash) },
    { label: "Credit carried forward", t: split(d.payment.carry_forward) },
  ];
  useReportKeys("GSTR-3B", () => [["Table", "Taxable", "IGST", "CGST", "SGST", "Cess"],
    ...lines.filter((l) => !l.heading).map((l) => [l.label, csvAmt(l.t?.taxable ?? l.value ?? 0), csvAmt(l.t?.igst ?? 0), csvAmt(l.t?.cgst ?? 0), csvAmt(l.t?.sgst ?? 0), csvAmt(l.t?.cess ?? 0)])]);
  return (
    <div className="report">
      <h2 className="report-title">GSTR-3B <span className="muted">{showDate(app.period.from)} to {showDate(app.period.to)}</span></h2>
      <Table<Line3b> rows={lines} rowClass={(l) => (l.heading ? "group" : "")} cols={[
        { head: "Table", cell: (l) => l.label },
        { head: "Taxable value", cell: (l) => (l.heading ? "" : l.t ? fmt(l.t.taxable, true) : fmt(l.value ?? 0)), num: true },
        { head: "IGST", cell: (l) => (l.t ? fmt(l.t.igst, true) : ""), num: true },
        { head: "CGST", cell: (l) => (l.t ? fmt(l.t.cgst, true) : ""), num: true },
        { head: "SGST/UTGST", cell: (l) => (l.t ? fmt(l.t.sgst, true) : ""), num: true },
        { head: "Cess", cell: (l) => (l.t ? fmt(l.t.cess, true) : ""), num: true },
      ]} />
      <p className="warn small">{NOTICE} ITC is set off in the statutory order (Section 49, Rule 88A): IGST credit first against IGST, then CGST/SGST; CGST and SGST credit never cross. Purchases on ledgers marked ITC blocked are excluded from credit (4(D)(1)); Rule 42 reversal is applied monthly and provisionally (common credit x exempt turnover / total turnover; no annual true-up, no Rule 43 capital goods, no interest).</p>
      <ReportHint />
    </div>
  );
}
