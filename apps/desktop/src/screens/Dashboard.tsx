// Dashboard: summary tiles from the Balance Sheet and Profit & Loss, plus monthly trend bars for sales, purchases and cash.
import { useEffect, useState } from "react";
import { api, errText, BalanceSheet, ProfitAndLoss, Row } from "../api";
import { useApp, useActive } from "../context";
import { fmt, showDate } from "../format";
import { monthRanges } from "../months";

export function Dashboard() {
  const app = useApp();
  const active = useActive();
  const [d, setD] = useState<{ bs: BalanceSheet; pl: ProfitAndLoss; cash: Row[] } | null>(null);
  const [stockValue, setStockValue] = useState<{ items: number; value: number }>({ items: 0, value: 0 });
  const [trend, setTrend] = useState<{ label: string; sales: number; purchase: number; cashIn: number; cashOut: number }[]>([]);
  useEffect(() => {
    if (!active) return;
    (async () => {
      const { from, to } = app.period;
      const [bs, pl] = await Promise.all([api.balanceSheet(from, to), api.profitAndLoss(from, to)]);
      const caId = bs.assets.find((i) => i.name === "Current Assets")?.group_id;
      setD({ bs, pl, cash: caId ? await api.trialBalance(from, to, caId) : [] });
      const st = await api.stockSummary(from, to);
      setStockValue({ items: st.filter((x) => x.closing.qty > 0).length, value: st.reduce((a, x) => a + x.closing.value, 0) });
      const gid = (n: string) => app.groups.find((g) => g.name === n)?.id;
      const months = monthRanges(from, to);
      const t = [];
      for (const m of months) {
        const grp = async (n: string) => {
          const id = gid(n);
          const rows = id ? await api.trialBalance(m.from, m.to, id) : [];
          return rows.filter((r) => r.kind === "ledger").reduce((s, r) => ({ dr: s.dr + r.bal.debit, cr: s.cr + r.bal.credit }), { dr: 0, cr: 0 });
        };
        const [sa, pu, ca, ba] = await Promise.all([grp("Sales Accounts"), grp("Purchase Accounts"), grp("Cash-in-Hand"), grp("Bank Accounts")]);
        t.push({ label: m.label, sales: sa.cr - sa.dr, purchase: pu.dr - pu.cr, cashIn: ca.dr + ba.dr, cashOut: ca.cr + ba.cr });
      }
      setTrend(t);
    })().catch((e) => app.notify(errText(e), "error"));
  }, [active, app.period]);
  if (!d) return <div className="pad muted">Loading…</div>;
  const amt = (items: { name: string; amount: number }[], n: string) => items.find((i) => i.name === n)?.amount ?? 0;
  const sub = `For ${showDate(app.period.from)}`;
  const Tile = ({ title, rows }: { title: string; rows: [string, string][] }) => (
    <div className="tile"><div className="tile-h">{title}</div><div className="tile-sub">{sub}</div>
      {rows.map(([k, v]) => <div key={k} className="tile-row"><span>{k}</span><span>{v}</span></div>)}</div>
  );
  const Bars = ({ title, a, b }: { title: string; a: (t: (typeof trend)[number]) => number; b?: (t: (typeof trend)[number]) => number }) => {
    const max = Math.max(1, ...trend.flatMap((t) => [Math.abs(a(t)), b ? Math.abs(b(t)) : 0]));
    return (
      <div className="tile"><div className="tile-h">{title}</div><div className="tile-sub">{sub}</div>
        <div className="bars">{trend.map((t) => (
          <div key={t.label} className="bar-col" title={`${t.label}: ${fmt(a(t))}${b ? ` / ${fmt(b(t))}` : ""}`}>
            <div className="bar-pair"><i className="bar a" style={{ height: `${(Math.abs(a(t)) * 100) / max}%` }} />{b && <i className="bar b" style={{ height: `${(Math.abs(b(t)) * 100) / max}%` }} />}</div>
            <span>{t.label.slice(0, 3)}</span>
          </div>))}</div>
      </div>
    );
  };
  return (
    <div className="dash">
      <Bars title="Sales Trend" a={(t) => t.sales} />
      <Bars title="Purchase Trend" a={(t) => t.purchase} />
      <Bars title="Cash In/Out Flow" a={(t) => t.cashIn} b={(t) => t.cashOut} />
      <Tile title="Trading Details" rows={[["Gross Profit", fmt(d.pl.gross_profit)], ["Nett Profit", fmt(d.pl.net_profit)],
        ["Sales Accounts", fmt(amt(d.pl.trading_credit, "Sales Accounts"))], ["Purchase Accounts", fmt(amt(d.pl.trading_debit, "Purchase Accounts"))]]} />
      <Tile title="Assets/Liabilities" rows={[["Current Assets", fmt(amt(d.bs.assets, "Current Assets"))], ["Current Liabilities", fmt(amt(d.bs.liabilities, "Current Liabilities"))],
        ["Total Assets", fmt(d.bs.total_assets)], ["Total Liabilities", fmt(d.bs.total_liabilities)]]} />
      <Tile title="Accounting Ratios" rows={(() => {
        const ca = amt(d.bs.assets, "Current Assets"), cl = amt(d.bs.liabilities, "Current Liabilities"), sales = amt(d.pl.trading_credit, "Sales Accounts");
        const pct = (n: number, den: number) => (den ? `${((n * 100) / den).toFixed(2)} %` : "-");
        return [["Current Ratio", cl ? `${(ca / cl).toFixed(2)} : 1` : "-"], ["Gross Profit %", pct(d.pl.gross_profit, sales)], ["Nett Profit %", pct(d.pl.net_profit, sales)]] as [string, string][];
      })()} />
      <Tile title="Inventory Details" rows={[["Items in stock", String(stockValue.items)], ["Closing stock value", fmt(stockValue.value)]]} />
      <Tile title="Cash/Bank Accounts" rows={d.cash.filter((r) => ["Cash-in-Hand", "Bank Accounts"].includes(r.name)).map((r): [string, string] => [r.name, fmt(Math.abs(r.bal.closing))])} />
      <Tile title="Receivables/Payables" rows={d.cash.filter((r) => r.name === "Sundry Debtors").map((r): [string, string] => ["Receivables", fmt(Math.abs(r.bal.closing))])
        .concat([["Payables (Current Liabilities)", fmt(amt(d.bs.liabilities, "Current Liabilities"))]])} />
    </div>
  );
}
