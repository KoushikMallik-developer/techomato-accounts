// Balance Sheet (horizontal): liabilities left, assets right, as at period end.
import { useEffect, useState } from "react";
import { api, errText, BalanceSheet as BS } from "../api";
import { useApp, useActive } from "../context";
import { TwoSide } from "../components/TwoSide";
import { showDate } from "../format";
import { TrialBalance } from "./TrialBalance";
import { ProfitLoss } from "./ProfitLoss";
import { useReportKeys, ReportHint, csvAmt } from "../components/ReportKeys";

export function BalanceSheet() {
  const app = useApp();
  const active = useActive();
  const [bs, setBs] = useState<BS | null>(null);
  useEffect(() => { if (active) api.balanceSheet(app.period.from, app.period.to).then(setBs).catch((e) => app.notify(errText(e), "error")); }, [active, app.period]);
  useReportKeys("Balance Sheet", () => !bs ? [] : [["Side", "Particulars", "Amount"],
    ...bs.liabilities.map((i) => ["Liabilities", i.name, csvAmt(i.amount)]),
    ...bs.assets.map((i) => ["Assets", i.name, csvAmt(i.amount)])]);
  if (!bs) return <div className="pad muted">Loading…</div>;
  return (
    <div className="report">
      <h2 className="report-title">Balance Sheet <span className="muted">as at {showDate(app.period.to)}</span></h2>
      <TwoSide sub={`as at ${showDate(app.period.to)}`} leftHead="Liabilities" rightHead="Assets"
        left={bs.liabilities.map((item) => ({ item }))} right={bs.assets.map((item) => ({ item }))}
        leftTotal={bs.total_liabilities} rightTotal={bs.total_assets}
        onDrill={(i) => app.push(<TrialBalance group={i.group_id} title={`Group Summary: ${i.name}`} />, i.name)} />
      {bs.total_assets !== bs.total_liabilities && <div className="warn">Balance Sheet does not tally — please report this.</div>}
      <p className="muted small noprint">Profit & Loss A/c shows accumulated profit. <a href="#" onClick={(e) => { e.preventDefault(); app.push(<ProfitLoss />, "Profit & Loss A/c"); }}>Open P&L</a></p>
      <ReportHint more="←/→ switch side" />
    </div>
  );
}
