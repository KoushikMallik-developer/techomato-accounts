// Profit & Loss A/c in horizontal format: trading section, gross profit, then indirect.
import { useEffect, useState } from "react";
import { api, errText, ProfitAndLoss } from "../api";
import { useApp, useActive } from "../context";
import { TwoSide, SideLine } from "../components/TwoSide";
import { showDate } from "../format";
import { TrialBalance } from "./TrialBalance";
import { useReportKeys, ReportHint, csvAmt } from "../components/ReportKeys";

export function ProfitLoss() {
  const app = useApp();
  const active = useActive();
  const [pl, setPl] = useState<ProfitAndLoss | null>(null);
  useEffect(() => { if (active) api.profitAndLoss(app.period.from, app.period.to).then(setPl).catch((e) => app.notify(errText(e), "error")); }, [active, app.period]);
  useReportKeys("Profit and Loss", () => !pl ? [] : [["Side", "Particulars", "Amount"],
    ...[...pl.trading_debit, ...pl.indirect_debit].map((i) => ["Dr", i.name, csvAmt(i.amount)]),
    ...[...pl.trading_credit, ...pl.indirect_credit].map((i) => ["Cr", i.name, csvAmt(i.amount)]),
    ["", "Gross Profit", csvAmt(pl.gross_profit)], ["", "Net Profit", csvAmt(pl.net_profit)]]);
  if (!pl) return <div className="pad muted">Loading…</div>;

  const gp = pl.gross_profit, np = pl.net_profit;
  const left: SideLine[] = [
    ...pl.trading_debit.map((item) => ({ item })),
    ...(gp > 0 ? [{ label: "Gross Profit c/o", amount: gp, strong: true }] : []),
    { label: "", amount: undefined },
    ...(gp < 0 ? [{ label: "Gross Loss b/f", amount: -gp, strong: true }] : []),
    ...pl.indirect_debit.map((item) => ({ item })),
    ...(np > 0 ? [{ label: "Net Profit", amount: np, strong: true }] : []),
  ];
  const right: SideLine[] = [
    ...pl.trading_credit.map((item) => ({ item })),
    ...(gp < 0 ? [{ label: "Gross Loss c/o", amount: -gp, strong: true }] : []),
    { label: "", amount: undefined },
    ...(gp > 0 ? [{ label: "Gross Profit b/f", amount: gp, strong: true }] : []),
    ...pl.indirect_credit.map((item) => ({ item })),
    ...(np < 0 ? [{ label: "Net Loss", amount: -np, strong: true }] : []),
  ];
  const sum = (xs: SideLine[]) => xs.reduce((s, l) => s + (l.item?.amount ?? l.amount ?? 0), 0);
  return (
    <div className="report">
      <h2 className="report-title">Profit & Loss A/c <span className="muted">{showDate(app.period.from)} to {showDate(app.period.to)}</span></h2>
      <TwoSide sub={`${showDate(app.period.from)} to ${showDate(app.period.to)}`} leftHead="Particulars (Dr)" rightHead="Particulars (Cr)" left={left} right={right}
        leftTotal={sum(left)} rightTotal={sum(right)}
        onDrill={(i) => app.push(<TrialBalance group={i.group_id} title={`Group Summary: ${i.name}`} />, i.name)} />
      <p className="muted small noprint">Opening and closing stock are valued per item (average cost or FIFO) from inventory movements.</p>
      <ReportHint more="←/→ switch side" />
    </div>
  );
}
