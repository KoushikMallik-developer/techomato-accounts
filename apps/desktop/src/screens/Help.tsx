import { SHORTCUTS } from "../keyboard";

const DESCRIPTIONS: Record<keyof typeof SHORTCUTS, string> = {
  help: "This help", date: "Change current/voucher date", period: "Change reporting period", company: "Select company",
  contra: "Contra voucher", payment: "Payment voucher", receipt: "Receipt voucher", journal: "Journal voucher",
  sales: "Sales voucher", purchase: "Purchase voucher", creditNote: "Credit Note", debitNote: "Debit Note",
  otherVouchers: "Other vouchers (any voucher type)", memorandum: "Memorandum voucher", stockJournal: "Stock Journal (transfers, consumption, production)", companyFeatures: "Alter company (F11)", configuration: "Configuration",
  accept: "Accept / save", createMaster: "Create master from a selection list", cancelVoucher: "Cancel voucher",
  print: "Print / save as PDF", export: "Export report to CSV (Excel)", back: "Back / quit",
};

export function Help() {
  return (
    <div className="report">
      <h2 className="report-title">Keyboard shortcuts</h2>
      <table className="grid compact">
        <tbody>
          {Object.entries(SHORTCUTS).map(([a, k]) => <tr key={a}><td className="kbd">{k}</td><td>{DESCRIPTIONS[a as keyof typeof SHORTCUTS]}</td></tr>)}
          <tr><td className="kbd">Enter</td><td>Select / move to next field / drill down</td></tr>
          <tr><td className="kbd">↑ ↓ PgUp PgDn</td><td>Move in lists and reports</td></tr>
          <tr><td className="kbd">Letter</td><td>Underlined letter selects a menu item</td></tr>
          <tr><td className="kbd">Alt+D</td><td>Delete master (only if unused)</td></tr>
          <tr><td className="kbd">Ctrl+H</td><td>Toggle item / accounting invoice</td></tr>
          <tr><td className="kbd">Ctrl+V</td><td>Toggle invoice / voucher mode (sales, purchase, notes)</td></tr>
        </tbody>
      </table>
      <p className="muted small">Esc to go back.</p>
    </div>
  );
}
