// Financial years: close a year (backup first, then lock it) or reopen the latest closed one.
import { useEffect, useState } from "react";
import { api, errText, FinancialYear } from "../api";
import { useApp, useActive } from "../context";
import { Table } from "../components/Table";
import { fmt, showDate } from "../format";
import { useKeys } from "../keyboard";

export function YearEnd() {
  const app = useApp();
  const active = useActive();
  const [years, setYears] = useState<FinancialYear[]>([]);
  const load = () => api.financialYears().then(setYears).catch((e) => app.notify(errText(e), "error"));
  useEffect(() => { load(); }, []);

  const close = async (y: FinancialYear) => {
    try {
      const warn = await api.closeChecklist(y.end);
      const text = warn.length ? `Warnings: ${warn.join("; ")}. ` : "";
      if (!(await app.confirm(`${text}Close year ending ${showDate(y.end)}? A backup is taken first and entries up to this date are locked.`))) return;
      await api.backup();
      await api.closeYear(y.end);
      await app.reload();
      app.notify(`Year ending ${showDate(y.end)} closed`);
      load();
    } catch (e) { app.notify(errText(e), "error"); }
  };
  const reopen = async (y: FinancialYear) => {
    if (!(await app.confirm(`Reopen year ending ${showDate(y.end)}?`))) return;
    try { await api.reopenYear(y.end); await app.reload(); app.notify("Year reopened"); load(); } catch (e) { app.notify(errText(e), "error"); }
  };
  useKeys({}, active);

  return (
    <div className="report">
      <h2 className="report-title">Financial Years</h2>
      <Table rows={years} empty="No financial years"
        cols={[
          { head: "From", cell: (y) => showDate(y.start) },
          { head: "To", cell: (y) => showDate(y.end) },
          { head: "Vouchers", cell: (y) => y.vouchers, num: true },
          { head: "Net Profit", cell: (y) => fmt(y.net_profit), num: true },
          { head: "Status", cell: (y) => y.closed ? `Closed by ${y.closed_by}` : "Open" },
        ]}
        onEnter={(y) => { if (!y.closed) close(y); }}
        extraKeys={(y) => ({ "Alt+R": () => { if (y?.closed) reopen(y); } })} />
      <p className="muted small">Enter close year · Alt+R reopen latest closed year · Esc back</p>
    </div>
  );
}
