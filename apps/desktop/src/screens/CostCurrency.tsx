// Cost centre and currency masters, exchange rates, and the cost centre / foreign currency reports.
import { useEffect, useState } from "react";
import { api, errText, CostRow, ExchangeRate, ForexRow } from "../api";
import { useApp, useActive } from "../context";
import { Table } from "../components/Table";
import { Picker } from "../components/Picker";
import { Field, useFormKeys } from "../components/Form";
import { useKeys } from "../keyboard";
import { fmt, parseDate, parseMinor, showDate, showMinor, drcr } from "../format";
import { useReportKeys, ReportHint, csvAmt } from "../components/ReportKeys";

// ---- cost centres ---------------------------------------------------------------

export function CostCentreForm({ id }: { id?: number }) {
  const app = useApp();
  const active = useActive();
  const existing = app.costCentres.find((c) => c.id === id);
  const [name, setName] = useState(existing?.name ?? "");
  const [parent, setParent] = useState<number | null>(existing?.parent_id ?? null);
  const save = async () => {
    try {
      await api.saveCostCentre(id ?? null, name, parent);
      await app.reload();
      app.notify(`Cost centre ${name} saved`);
      app.pop();
    } catch (e) { app.notify(errText(e), "error"); }
  };
  const del = async () => {
    if (!(await app.confirm(`Delete cost centre ${name}?`))) return;
    try { await api.deleteCostCentre(id!); await app.reload(); app.notify("Cost centre deleted"); app.pop(); } catch (e) { app.notify(errText(e), "error"); }
  };
  useFormKeys(save);
  useKeys({ "Alt+D": () => { if (id) del(); } }, active);
  return (
    <div className="form narrow" data-form>
      <h2 className="form-title">Cost Centre {id ? "Alteration" : "Creation"}</h2>
      <Field label="Name"><input autoFocus value={name} onChange={(e) => setName(e.target.value)} /></Field>
      <Field label="Under" hint="Leave empty for a primary cost centre">
        <Picker title="List of Cost Centres" allowEmpty value={parent} onChange={setParent}
          options={app.costCentres.filter((c) => c.id !== id).map((c) => ({ id: c.id, name: c.name }))} />
      </Field>
      <p className="muted small">Ctrl+A accept{id ? " · Alt+D delete" : ""} · Esc quit</p>
    </div>
  );
}

export function CostCentreAlter() {
  const app = useApp();
  return (
    <div className="form narrow" data-form>
      <Field label="Name of Cost Centre">
        <Picker autoFocus title="List of Cost Centres" value={null} options={app.costCentres.map((c) => ({ id: c.id, name: c.name }))}
          onChange={(id) => id && app.push(<CostCentreForm id={id} />, "Cost Centre Alteration")} />
      </Field>
    </div>
  );
}

export function CostCentreSummary() {
  const app = useApp();
  const active = useActive();
  const [rows, setRows] = useState<CostRow[]>([]);
  useEffect(() => {
    if (active) api.costCentreSummary(app.period.from, app.period.to).then(setRows).catch((e) => app.notify(errText(e), "error"));
  }, [active, app.period.from, app.period.to]);
  useReportKeys("Cost Centre Summary", () => [["Cost centre", "Debit", "Credit"], ...rows.map((r) => [r.path, csvAmt(r.debit), csvAmt(r.credit)])]);
  return (
    <div className="report">
      <h2 className="report-title">Cost Centre Summary <span className="muted">{showDate(app.period.from)} to {showDate(app.period.to)}</span></h2>
      <Table rows={rows} cols={[
        { head: "Cost centre", cell: (r) => r.path },
        { head: "Debit", cell: (r) => fmt(r.debit, true), num: true, width: "140px" },
        { head: "Credit", cell: (r) => fmt(r.credit, true), num: true, width: "140px" },
      ]}
        onEnter={(r) => app.push(<CostCentreBreakup row={r} />, r.path)}
        empty="No cost centres yet — Create → Cost Centre" />
      <p className="muted small">Each centre includes its sub-centres. Only allocated amounts appear; enter a cost centre on expense/income lines in a voucher.</p>
      <ReportHint more="Enter ledger-wise breakup" />
    </div>
  );
}

function CostCentreBreakup({ row }: { row: CostRow }) {
  const app = useApp();
  const [rows, setRows] = useState<[string, number, number][]>([]);
  useEffect(() => { api.costCentreBreakup(row.id, app.period.from, app.period.to).then(setRows).catch((e) => app.notify(errText(e), "error")); }, []);
  useReportKeys(`Cost centre ${row.path}`, () => [["Ledger", "Debit", "Credit"], ...rows.map((r) => [r[0], csvAmt(r[1]), csvAmt(r[2])])]);
  return (
    <div className="report">
      <h2 className="report-title">{row.path} <span className="muted">ledger-wise</span></h2>
      <Table rows={rows} cols={[
        { head: "Ledger", cell: (r) => r[0] },
        { head: "Debit", cell: (r) => fmt(r[1], true), num: true, width: "140px" },
        { head: "Credit", cell: (r) => fmt(r[2], true), num: true, width: "140px" },
      ]} empty="No allocations in this period" />
      <ReportHint />
    </div>
  );
}

// ---- currencies and rates ---------------------------------------------------------

export function CurrencyForm({ id }: { id?: number }) {
  const app = useApp();
  const existing = app.currencies.find((c) => c.id === id);
  const [symbol, setSymbol] = useState(existing?.symbol ?? "");
  const [name, setName] = useState(existing?.name ?? "");
  const [decimals, setDecimals] = useState(String(existing?.decimals ?? 2));
  const save = async () => {
    const d = Number(decimals);
    if (!Number.isInteger(d)) return app.notify("Decimal places must be 0 to 3", "error");
    try {
      await api.saveCurrency({ id: id ?? null, symbol, name, decimals: d });
      await app.reload();
      app.notify(`Currency ${symbol.toUpperCase()} saved`);
      app.pop();
    } catch (e) { app.notify(errText(e), "error"); }
  };
  useFormKeys(save);
  return (
    <div className="form narrow" data-form>
      <h2 className="form-title">Currency {id ? "Alteration" : "Creation"}</h2>
      <Field label="Symbol" hint="e.g. USD"><input autoFocus value={symbol} maxLength={8} onChange={(e) => setSymbol(e.target.value.toUpperCase())} /></Field>
      <Field label="Formal name"><input value={name} onChange={(e) => setName(e.target.value)} /></Field>
      <Field label="Decimal places" hint="Minor-unit digits: 2 for USD, 0 for JPY"><input className="num" value={decimals} onChange={(e) => setDecimals(e.target.value)} /></Field>
      <p className="muted small">Ctrl+A accept · Esc quit. Rates are entered under Alter → Currency → Enter.</p>
    </div>
  );
}

export function CurrencyAlter() {
  const app = useApp();
  return (
    <div className="form narrow" data-form>
      <Field label="Currency">
        <Picker autoFocus title="List of Currencies" value={null} options={app.currencies.map((c) => ({ id: c.id!, name: c.symbol, hint: c.name }))}
          onChange={(id) => id && app.push(<ExchangeRates currencyId={id} />, "Exchange Rates")} />
      </Field>
    </div>
  );
}

function ExchangeRates({ currencyId }: { currencyId: number }) {
  const app = useApp();
  const active = useActive();
  const cur = app.currencies.find((c) => c.id === currencyId)!;
  const [rows, setRows] = useState<ExchangeRate[]>([]);
  const load = () => api.exchangeRates(currencyId).then(setRows).catch((e) => app.notify(errText(e), "error"));
  useEffect(() => { if (active) load(); }, [active]);
  return (
    <div className="report">
      <h2 className="report-title">{cur.symbol} exchange rates <span className="muted">1 {cur.symbol} = ₹ rate</span></h2>
      <Table rows={rows} cols={[
        { head: "Effective from", cell: (r) => showDate(r.date), width: "160px" },
        { head: "Rate (₹)", cell: (r) => showMinor(r.rate_e4, 4), num: true },
      ]}
        onEnter={(r) => app.push(<RateForm currencyId={currencyId} rate={r} />, "Exchange Rate")}
        extraKeys={() => ({ "Alt+C": () => app.push(<RateForm currencyId={currencyId} />, "Exchange Rate") })}
        empty="No rates yet — press Alt+C" />
      <p className="muted small">A voucher uses the latest rate on or before its date (you can override it on the line).</p>
      <ReportHint more="Alt+C add rate · Enter alter" />
    </div>
  );
}

function RateForm({ currencyId, rate }: { currencyId: number; rate?: ExchangeRate }) {
  const app = useApp();
  const [date, setDate] = useState(showDate(rate?.date ?? app.vDate));
  const [r, setR] = useState(rate ? showMinor(rate.rate_e4, 4) : "");
  const save = async () => {
    const d = parseDate(date), e4 = parseMinor(r, 4);
    if (!d || !e4 || e4 <= 0) return app.notify("Check the date and rate (up to 4 decimals)", "error");
    try { await api.saveExchangeRate({ currency_id: currencyId, date: d, rate_e4: e4 }); app.notify("Rate saved"); app.pop(); } catch (e) { app.notify(errText(e), "error"); }
  };
  useFormKeys(save);
  return (
    <div className="form narrow" data-form>
      <h2 className="form-title">Exchange Rate</h2>
      <Field label="Effective from"><input autoFocus value={date} onChange={(e) => setDate(e.target.value)} /></Field>
      <Field label="Rate (₹ per 1 unit)"><input className="num" value={r} onChange={(e) => setR(e.target.value)} /></Field>
      <p className="muted small">Ctrl+A accept · Esc quit</p>
    </div>
  );
}

export function ForexPosition() {
  const app = useApp();
  const active = useActive();
  const [rows, setRows] = useState<ForexRow[]>([]);
  useEffect(() => { if (active) api.forexPosition(app.period.to).then(setRows).catch((e) => app.notify(errText(e), "error")); }, [active, app.period.to]);
  const cur = (r: ForexRow) => app.currencies.find((c) => c.symbol === r.symbol)?.decimals ?? 2;
  useReportKeys("Foreign currency position", () => [["Ledger", "Currency", "Foreign balance", "Book value", "Rate", "At closing rate", "Difference"],
    ...rows.map((r) => [r.ledger, r.symbol, showMinor(r.fc_balance, cur(r)), csvAmt(r.book_inr), r.rate_e4 ? showMinor(r.rate_e4, 4) : "", r.revalued_inr === null ? "" : csvAmt(r.revalued_inr), r.difference === null ? "" : csvAmt(r.difference)])]);
  return (
    <div className="report">
      <h2 className="report-title">Foreign Currency Position <span className="muted">as at {showDate(app.period.to)}</span></h2>
      <Table rows={rows} cols={[
        { head: "Ledger", cell: (r) => r.ledger },
        { head: "Foreign balance", cell: (r) => `${showMinor(Math.abs(r.fc_balance), cur(r))} ${r.symbol} ${r.fc_balance < 0 ? "Cr" : "Dr"}`, num: true, width: "190px" },
        { head: "Book value (₹)", cell: (r) => drcr(r.book_inr), num: true, width: "150px" },
        { head: "Rate", cell: (r) => (r.rate_e4 ? showMinor(r.rate_e4, 4) : "no rate"), num: true, width: "100px" },
        { head: "At closing rate (₹)", cell: (r) => (r.revalued_inr === null ? "" : drcr(r.revalued_inr)), num: true, width: "160px" },
        { head: "Difference (₹)", cell: (r) => (r.difference === null ? "" : fmt(r.difference)), num: true, width: "140px" },
      ]} empty="No foreign-currency ledgers — set a currency on a ledger" />
      <p className="muted small">Difference = value at the latest rate less the book value (+ increases the debit balance). It is a report: post an exchange-difference journal if you want it in the books.</p>
      <ReportHint />
    </div>
  );
}
