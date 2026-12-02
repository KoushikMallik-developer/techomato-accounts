// Tally-style button panel: the right-hand column of function keys and the bottom row of quick keys.
// Slots are fixed by screen kind, so a key keeps its place from screen to screen. A slot with no
// action is shown greyed (the feature is not on this screen); nothing here is a fake button.
import { SHORTCUTS } from "../keyboard";

export type Kind = "gateway" | "voucher" | "report" | "list";
type Slot = [key: string, label: string, run?: string | (() => void)];

const REPORT = /Movement|Cost Estimation|Verification|Advances|Repeated|Holiday|Highest|Query|Statistics|Cash\/Bank|Overdue|Flow|Negative|Ratio|Dashboard|Balance Sheet|Profit|Trial|Day Book|Ledger|Outstanding|Receivable|Payable|Stock|Godown|GSTR|GST Reports|Register|Summary|Statement|Position|Reorder|Budget|Inventory Books|Login History|Audit/i;

export function kindOf(title: string | undefined): Kind {
  if (!title) return "gateway";
  if (title === "Gateway of Techomato") return "gateway";
  if (/^Voucher (Creation|Alteration)$/.test(title)) return "voucher";
  if (REPORT.test(title) && !/Creation|Alteration/.test(title)) return "report";
  return "list";
}

/** Fire a key at the app as if it were typed (the keyboard layers pick it up). */
export function press(spec: string) {
  const parts = spec.split("+");
  const key = parts[parts.length - 1];
  const e = new KeyboardEvent("keydown", {
    key: key.length === 1 ? key.toLowerCase() : key, bubbles: true, cancelable: true,
    ctrlKey: parts.includes("Ctrl"), altKey: parts.includes("Alt"),
  });
  (document.activeElement ?? document.body).dispatchEvent(e);
}

export function RightPanel({ kind, base, date, period, company }: {
  kind: Kind; base?: string; date: () => void; period: () => void; company: () => void;
}) {
  const top: Slot[] = [["F2", kind === "report" ? "Period" : "Date", kind === "report" ? period : date], ["F3", "Company", company]];
  const vch = (k: string, n: string): Slot => [k, n, base === n ? undefined : SHORTCUTS[k === "F4" ? "contra" : k === "F5" ? "payment" : k === "F6" ? "receipt" : k === "F7" ? "journal" : k === "F8" ? "sales" : "purchase"]];
  const groups: Slot[][] =
    kind === "voucher" ? [
      top,
      [vch("F4", "Contra"), vch("F5", "Payment"), vch("F6", "Receipt"), vch("F7", "Journal"), vch("F8", "Sales"), vch("F9", "Purchase"), ["F10", "Other Vouchers", "F10"]],
      [["F", "Autofill"], ["H", "Change Mode"], ["I", "More Details"], ["O", "Related Reports"]],
      [["L", "Optional", "Ctrl+L"], ["T", "Post-Dated", "Ctrl+T"]],
      [["J", "Stat Adjustment"], ["U", "Unused Vch No."]],
    ] : kind === "report" ? [
      top,
      [["F4", ""], ["F5", ""], ["F6", ""], ["F7", ""], ["F8", ""], ["F9", ""], ["F10", ""]],
      [["B", "Basis of Values"], ["H", "Change View"], ["J", "Exception Reports"], ["L", "Save View"]],
      [["E", "Apply Filter"], ["E", "Filter Details"]],
      [["C", "New Column"], ["A", "Alter Column"], ["D", "Delete Column"], ["N", "Auto Column"]],
    ] : kind === "list" ? [top] : [top];
  return (
    <nav className="buttonbar" aria-label="Function keys">
      {groups.map((g, gi) => (
        <div className="kgroup" key={gi}>
          {g.map(([k, label, run], i) => {
            const letter = k.length === 1;
            const on = run !== undefined;
            return (
              <button key={i} className={`fkey ${on ? "" : "off"}`} disabled={!on} tabIndex={-1}
                onClick={() => (typeof run === "function" ? run() : run && press(run))}>
                <span className="fk">{letter ? <u>{k}</u> : k}</span>{label && <>:&nbsp;{label}</>}
              </button>
            );
          })}
        </div>
      ))}
    </nav>
  );
}

export function BottomBar({ kind, voucherSaved, title }: { kind: Kind; voucherSaved?: boolean; title?: string }) {
  // Ten slots before F12; positions follow Tally's.
  const at: Record<number, Slot> = { 0: ["Q", "Quit", "Escape"] };
  if (kind === "voucher") {
    at[3] = ["A", "Accept", "Ctrl+A"];
    if (voucherSaved) at[7] = ["X", "Cancel Vch", "Alt+X"]; else at[7] = ["X", "Cancel Vch"];
    at[6] = ["D", "Delete"];
  }
  if (kind === "report") { at[2] = ["Space", "Select"]; at[8] = ["R", "Remove Line"]; at[9] = ["U", "Restore Line"]; }
  if (title === "Day Book") {
    at[1] = ["Enter", "Alter", "Enter"]; at[3] = ["A", "Add Vch", "A"]; at[4] = ["2", "Duplicate Vch", "2"]; at[5] = ["I", "Insert Vch", "I"];
    at[6] = ["D", "Delete", "D"]; at[7] = ["X", "Cancel Vch", "Alt+X"];
  }
  return (
    <div className="kbottom">
      {Array.from({ length: 10 }, (_, i) => {
        const s = at[i];
        return s ? (
          <button key={i} className={`kb ${s[2] ? "" : "off"}`} disabled={!s[2]} tabIndex={-1} onClick={() => s[2] && typeof s[2] === "string" && press(s[2])}>
            <span className="fk">{s[0].length === 1 ? <u>{s[0]}</u> : s[0]}</span>:&nbsp;{s[1]}
          </button>
        ) : <span key={i} className="kb blank" />;
      })}
      <button className="kb f12" tabIndex={-1} onClick={() => press(SHORTCUTS.configuration)}><span className="fk">F12</span>:&nbsp;Configure</button>
    </div>
  );
}
