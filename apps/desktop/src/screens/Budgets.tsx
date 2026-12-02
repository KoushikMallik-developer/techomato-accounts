// Budgets: annual target per income/expense ledger against what has been booked so far.
import { useEffect, useState } from "react";
import { api, errText, BudgetRow } from "../api";
import { useApp, useActive } from "../context";
import { Table } from "../components/Table";
import { Picker } from "../components/Picker";
import { Field, useFormKeys } from "../components/Form";
import { useKeys } from "../keyboard";
import { fmt, parsePaise, showDate } from "../format";

function BudgetForm({ date, row }: { date: string; row?: BudgetRow }) {
  const app = useApp();
  const [ledger, setLedger] = useState<number | null>(row?.ledger_id ?? null);
  const [amount, setAmount] = useState(row ? fmt(row.budget) : "");
  const options = app.ledgers
    .filter((l) => ["Income", "Expenses"].includes(app.groups.find((g) => g.id === l.group_id)?.nature ?? ""))
    .map((l) => ({ id: l.id, name: l.name }));
  const save = async () => {
    const p = parsePaise(amount);
    if (ledger === null || p === null) { app.notify("Choose a ledger and enter an amount", "error"); return; }
    try { await api.saveBudget(ledger, date, p); app.notify("Budget saved"); app.pop(); } catch (e) { app.notify(errText(e), "error"); }
  };
  useFormKeys(save);
  return (
    <div className="form narrow" data-form>
      <h2 className="form-title">Budget</h2>
      <Field label="Ledger"><Picker autoFocus title="Income & expense ledgers" value={ledger} onChange={setLedger} options={options} /></Field>
      <Field label="Annual budget" hint="0 removes the budget"><input value={amount} onChange={(e) => setAmount(e.target.value)} /></Field>
      <p className="muted small">Ctrl+A accept - Esc quit</p>
    </div>
  );
}

export function Budgets() {
  const app = useApp();
  const active = useActive();
  const [rows, setRows] = useState<BudgetRow[]>([]);
  useEffect(() => {
    if (active) api.budgetReport(app.period.to).then(setRows).catch((e) => app.notify(errText(e), "error"));
  }, [active, app.period.to]);
  useKeys({ "Alt+C": () => app.push(<BudgetForm date={app.period.to} />, "Budget") }, active);
  return (
    <div className="report">
      <h2 className="report-title">Budgets <span className="muted">year ending {showDate(app.period.to)}</span></h2>
      <Table rows={rows} empty="No budgets set - Alt+C to add one"
        cols={[
          { head: "Ledger", cell: (r) => r.name },
          { head: "Type", cell: (r) => r.nature, width: "100px" },
          { head: "Budget", cell: (r) => fmt(r.budget), num: true, width: "140px" },
          { head: "Actual", cell: (r) => fmt(r.actual), num: true, width: "140px" },
          { head: "Balance", cell: (r) => fmt(r.budget - r.actual), num: true, width: "140px" },
          { head: "Used %", cell: (r) => `${Math.round((r.actual * 100) / r.budget)}%`, num: true, width: "80px" },
        ]}
        onEnter={(r) => app.push(<BudgetForm date={app.period.to} row={r} />, "Budget")} />
      <p className="muted small">Alt+C add - Enter change - set 0 to remove. Balance is budget minus actual; a negative balance means over budget (or ahead of target for income).</p>
    </div>
  );
}
