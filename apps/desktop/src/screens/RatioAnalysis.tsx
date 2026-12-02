// Ratio Analysis, laid out like Tally's: principal groups on the left, principal ratios on the right.
// Ratios are derived from the Balance Sheet and Profit & Loss; money stays in paise, only the ratios are decimals.
import { useEffect, useState } from "react";
import { api, errText, BalanceSheet, ProfitAndLoss, Row } from "../api";
import { useApp, useActive } from "../context";
import { fmt, showDate } from "../format";

const find = (items: { name: string; amount: number; group_id: number | null }[], name: string) => items.find((i) => i.name === name);

export function RatioAnalysis() {
  const app = useApp();
  const active = useActive();
  const [d, setD] = useState<{ bs: BalanceSheet; pl: ProfitAndLoss; ca: Row[]; cl: Row[] } | null>(null);
  useEffect(() => {
    if (!active) return;
    (async () => {
      const { from, to } = app.period;
      const [bs, pl] = await Promise.all([api.balanceSheet(from, to), api.profitAndLoss(from, to)]);
      const caId = find(bs.assets, "Current Assets")?.group_id, clId = find(bs.liabilities, "Current Liabilities")?.group_id;
      const [ca, cl] = await Promise.all([caId ? api.trialBalance(from, to, caId) : [], clId ? api.trialBalance(from, to, clId) : []]);
      setD({ bs, pl, ca, cl });
    })().catch((e) => app.notify(errText(e), "error"));
  }, [active, app.period]);
  if (!d) return <div className="pad muted">Loading…</div>;

  const bal = (rows: Row[], name: string) => Math.abs(rows.find((r) => r.name === name)?.bal.closing ?? 0);
  const CA = find(d.bs.assets, "Current Assets")?.amount ?? 0, CL = find(d.bs.liabilities, "Current Liabilities")?.amount ?? 0;
  const stock = bal(d.ca, "Stock-in-Hand") || (find(d.pl.trading_credit, "Closing Stock")?.amount ?? 0);
  const debtors = bal(d.ca, "Sundry Debtors");
  const sales = find(d.pl.trading_credit, "Sales Accounts")?.amount ?? 0;
  const purchase = find(d.pl.trading_debit, "Purchase Accounts")?.amount ?? 0;
  const indirect = d.pl.indirect_debit.reduce((s, i) => s + i.amount, 0);
  const loans = find(d.bs.liabilities, "Loans (Liability)")?.amount ?? 0;
  const capital = find(d.bs.liabilities, "Capital Account")?.amount ?? 0;
  const np = d.pl.net_profit, wc = CA - CL;
  const r = (n: number, den: number, suffix = "") => (den ? `${(n / den).toFixed(2)}${suffix}` : "");
  const pct = (n: number, den: number) => (den ? `${((n * 100) / den).toFixed(2)} %` : "");
  const groups: [string, number | null, string?][] = [
    ["Working Capital", wc], ["Cash-in-Hand", bal(d.ca, "Cash-in-Hand")], ["Bank Accounts", bal(d.ca, "Bank Accounts")], ["Bank OD A/c", bal(d.cl, "Bank OD A/c")],
    ["Sundry Debtors", debtors, "(due till today)"], ["Sundry Creditors", bal(d.cl, "Sundry Creditors"), "(due till today)"],
    ["Sales Accounts", sales], ["Purchase Accounts", purchase], ["Stock-in-Hand", stock], ["Nett Profit", np],
  ];
  const ratios: [string, string, string?][] = [
    ["Current Ratio", r(CA, CL, " : 1"), "(Current Assets : Current Liabilities)"],
    ["Quick Ratio", r(CA - stock, CL, " : 1"), "(Current Assets-Stock-in-Hand : Current Liabilities)"],
    ["Debt/Equity Ratio", r(loans, capital + np, " : 1"), "(Loans (Liability) : Capital Account + Nett Profit)"],
    ["Gross Profit %", pct(d.pl.gross_profit, sales)], ["Nett Profit %", pct(np, sales)],
    ["Operating Cost %", pct(purchase + indirect, sales), "(as percentage of Sales Accounts)"],
    ["Recv. Turnover in days", debtors && sales ? `${Math.round((debtors * 365) / sales)} days` : "", "(payment performance of Debtors)"],
    ["Return on Investment %", pct(np, capital + np), "(Nett Profit / Capital Account + Nett Profit)"],
    ["Return on Wkg. Capital %", pct(np, wc), "(Nett Profit / Working Capital) %"],
    ["Wkg. Capital Turnover", r(sales, wc), "(Sales Accounts / Working Capital)"],
    ["Inventory Turnover", r(sales, stock), "(Sales Accounts / Closing Stock)"],
  ];
  const cap = <span className="cap"><b>{app.company?.name}</b><br />For {showDate(app.period.from)}</span>;
  return (
    <div className="report ratio">
      <div className="ratio-cols">
        <div><div className="ratio-h"><span className="sp">Principal Groups</span>{cap}</div>
          {groups.map(([n, v, sub], i) => <div key={n} className={`ratio-row ${i === 0 ? "sel" : ""}`}><b>{n}</b><span>{v === null ? "" : fmt(v)}</span>{sub && <i className="ratio-sub">{sub}</i>}</div>)}</div>
        <div><div className="ratio-h"><span className="sp">Principal Ratios</span>{cap}</div>
          {ratios.map(([n, v, f]) => <div key={n} className="ratio-row"><b>{n}</b><span>{v}</span>{f && <i className="ratio-sub">{f}</i>}</div>)}</div>
      </div>
    </div>
  );
}
