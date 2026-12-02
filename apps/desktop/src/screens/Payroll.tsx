// Payroll: employees, the monthly salary run (posts one journal) and payslip data per run.
import { useEffect, useState } from "react";
import { api, errText, Employee, PayrollLine, PayrollRun } from "../api";
import { useApp, useActive } from "../context";
import { Table } from "../components/Table";
import { Picker } from "../components/Picker";
import { Field, useFormKeys } from "../components/Form";
import { useKeys, SHORTCUTS } from "../keyboard";
import { savePdf } from "./InvoicePrint";
import { fmt, parsePaise, parseRate, showRate } from "../format";

function EmployeeForm({ e }: { e?: Employee }) {
  const app = useApp();
  const [name, setName] = useState(e?.name ?? "");
  const [gross, setGross] = useState(e ? fmt(e.monthly_gross) : "");
  const [ded, setDed] = useState(e ? showRate(e.deduction_bp) : "0");
  const [active, setActive] = useState(e?.active ?? true);
  const save = async () => {
    const g = parsePaise(gross), d = parseRate(ded);
    if (g === null || d === null) { app.notify("Enter a valid gross pay and a deduction between 0 and 100", "error"); return; }
    try {
      await api.saveEmployee({ id: e?.id ?? null, name, monthly_gross: g, deduction_bp: d, active });
      app.notify("Employee saved"); app.pop();
    } catch (x) { app.notify(errText(x), "error"); }
  };
  useFormKeys(save);
  return (
    <div className="form narrow" data-form>
      <h2 className="form-title">Employee</h2>
      <Field label="Name"><input autoFocus value={name} onChange={(x) => setName(x.target.value)} /></Field>
      <Field label="Monthly gross pay"><input value={gross} onChange={(x) => setGross(x.target.value)} /></Field>
      <Field label="Deduction %" hint="PF / TDS etc. as a share of earned pay"><input value={ded} onChange={(x) => setDed(x.target.value)} /></Field>
      <Field label="Active">
        <select value={active ? "Yes" : "No"} onChange={(x) => setActive(x.target.value === "Yes")}><option>Yes</option><option>No</option></select>
      </Field>
      <p className="muted small">Ctrl+A accept - Esc quit</p>
    </div>
  );
}

function Employees() {
  const app = useApp();
  const active = useActive();
  const [rows, setRows] = useState<Employee[]>([]);
  useEffect(() => { if (active) api.employees().then(setRows).catch((x) => app.notify(errText(x), "error")); }, [active]);
  useKeys({ "Alt+C": () => app.push(<EmployeeForm />, "Employee") }, active);
  return (
    <div className="report">
      <h2 className="report-title">Employees</h2>
      <Table rows={rows} empty="No employees - Alt+C to add one"
        cols={[
          { head: "Name", cell: (r) => r.name },
          { head: "Monthly gross", cell: (r) => fmt(r.monthly_gross), num: true, width: "150px" },
          { head: "Deduction %", cell: (r) => showRate(r.deduction_bp), num: true, width: "110px" },
          { head: "Active", cell: (r) => r.active ? "Yes" : "No", width: "80px" },
        ]}
        onEnter={(r) => app.push(<EmployeeForm e={r} />, "Employee")} />
      <p className="muted small">Alt+C add - Enter change</p>
    </div>
  );
}

function RunPayroll() {
  const app = useApp();
  const [month, setMonth] = useState(new Date().toISOString().slice(0, 7));
  const [staff, setStaff] = useState<Employee[]>([]);
  const [unpaid, setUnpaid] = useState<Record<number, string>>({});
  const [exp, setExp] = useState<number | null>(null);
  const [pay, setPay] = useState<number | null>(null);
  const [ded, setDed] = useState<number | null>(null);
  useEffect(() => { api.employees().then((r) => setStaff(r.filter((x) => x.active))); }, []);
  const opts = app.ledgers.map((l) => ({ id: l.id, name: l.name }));
  const save = async () => {
    if (exp === null || pay === null || ded === null) { app.notify("Choose the three ledgers", "error"); return; }
    try {
      const u = staff.map((s) => [s.id, parseInt(unpaid[s.id] || "0", 10) || 0] as [number, number]);
      await api.runPayroll(month, exp, pay, ded, u);
      app.notify(`Payroll for ${month} posted`); app.pop();
    } catch (x) { app.notify(errText(x), "error"); }
  };
  useFormKeys(save);
  return (
    <div className="form" data-form>
      <h2 className="form-title">Run Payroll</h2>
      <Field label="Month" hint="YYYY-MM"><input autoFocus value={month} onChange={(x) => setMonth(x.target.value)} /></Field>
      <Field label="Salary expense ledger"><Picker title="Ledgers" value={exp} onChange={setExp} options={opts} /></Field>
      <Field label="Salary payable ledger"><Picker title="Ledgers" value={pay} onChange={setPay} options={opts} /></Field>
      <Field label="Deductions payable ledger"><Picker title="Ledgers" value={ded} onChange={setDed} options={opts} /></Field>
      {staff.map((s) => (
        <Field key={s.id} label={`Unpaid days - ${s.name}`}>
          <input value={unpaid[s.id] ?? ""} onChange={(x) => setUnpaid({ ...unpaid, [s.id]: x.target.value })} />
        </Field>
      ))}
      <p className="muted small">Posts one journal dated the last day of the month - Ctrl+A accept - Esc quit</p>
    </div>
  );
}

function PayslipPrint({ month, rows }: { month: string; rows: PayrollLine[] }) {
  const app = useApp();
  const active = useActive();
  const [words, setWords] = useState<string[]>([]);
  useEffect(() => { Promise.all(rows.map((r) => api.amountWords(r.gross - r.deduction))).then(setWords); }, []);
  useKeys({ [SHORTCUTS.print]: () => window.print(), "Alt+S": () => { savePdf(`Payslips ${month}`, app.notify); } }, active);
  return (
    <div className="invoice-wrap">
      <style>{`@media print { @page { size: A5 landscape; margin: 10mm; } }`}</style>
      <p className="muted small noprint">One payslip per page - Ctrl+P print - Alt+S save PDF - Esc back</p>
      {rows.map((r, i) => (
        <div key={r.employee_id} className="invoice a5 payslip">
          <header className="inv-head"><div><h1>{app.company?.name}</h1><div className="pre">{app.company?.address}</div></div></header>
          <h2 className="inv-title">PAYSLIP - {month}</h2>
          <div className="inv-meta"><div><b>Employee:</b> {r.name}</div><div><b>Unpaid days:</b> {r.unpaid_days}</div></div>
          <table className="inv-lines">
            <thead><tr><th className="l">Particulars</th><th className="r">Amount</th></tr></thead>
            <tbody>
              <tr><td className="l">Earned pay</td><td className="r">{fmt(r.gross)}</td></tr>
              <tr><td className="l">Deductions</td><td className="r">{fmt(r.deduction)}</td></tr>
              <tr><td className="l"><b>Net pay</b></td><td className="r"><b>{fmt(r.gross - r.deduction)}</b></td></tr>
            </tbody>
          </table>
          <div className="inv-words"><b>Amount in words:</b> {words[i]}</div>
          <footer className="inv-foot"><span className="inv-sign">Employer signature</span></footer>
        </div>
      ))}
    </div>
  );
}

function Payslips({ month }: { month: string }) {
  const app = useApp();
  const active = useActive();
  const [rows, setRows] = useState<PayrollLine[]>([]);
  useEffect(() => { api.payrollLines(month).then(setRows).catch((x) => app.notify(errText(x), "error")); }, []);
  useKeys({ "Alt+P": () => app.push(<PayslipPrint month={month} rows={rows} />, "Print Payslips") }, active);
  return (
    <div className="report">
      <h2 className="report-title">Payslips <span className="muted">{month}</span> <span className="muted small">Alt+P print</span></h2>
      <Table rows={rows}
        cols={[
          { head: "Employee", cell: (r) => r.name },
          { head: "Unpaid days", cell: (r) => r.unpaid_days, num: true, width: "110px" },
          { head: "Earned", cell: (r) => fmt(r.gross), num: true, width: "140px" },
          { head: "Deduction", cell: (r) => fmt(r.deduction), num: true, width: "140px" },
          { head: "Net pay", cell: (r) => fmt(r.gross - r.deduction), num: true, width: "140px" },
        ]}
        foot={["Total", "", fmt(rows.reduce((a, r) => a + r.gross, 0)), fmt(rows.reduce((a, r) => a + r.deduction, 0)), fmt(rows.reduce((a, r) => a + r.gross - r.deduction, 0))]} />
    </div>
  );
}

export function Payroll() {
  const app = useApp();
  const active = useActive();
  const [rows, setRows] = useState<PayrollRun[]>([]);
  useEffect(() => { if (active) api.payrollRuns().then(setRows).catch((x) => app.notify(errText(x), "error")); }, [active]);
  useKeys({
    "Alt+R": () => app.push(<RunPayroll />, "Run Payroll"),
    "Alt+E": () => app.push(<Employees />, "Employees"),
  }, active);
  return (
    <div className="report">
      <h2 className="report-title">Payroll</h2>
      <Table rows={rows} empty="No payroll run yet - Alt+E employees, Alt+R run payroll"
        cols={[
          { head: "Month", cell: (r) => r.month },
          { head: "Gross", cell: (r) => fmt(r.gross), num: true, width: "150px" },
          { head: "Deductions", cell: (r) => fmt(r.deduction), num: true, width: "150px" },
          { head: "Net", cell: (r) => fmt(r.gross - r.deduction), num: true, width: "150px" },
        ]}
        onEnter={(r) => app.push(<Payslips month={r.month} />, `Payslips ${r.month}`)} />
      <p className="muted small">Alt+E employees - Alt+R run payroll - Enter payslips. To undo a run, cancel its journal voucher (Day Book).</p>
    </div>
  );
}
