// Money and date helpers. Money crosses the IPC boundary as integer paise (exact in JS
// up to 9e15), never as floating-point rupees.

/** Parse "1,23,456.5" -> 12345650 paise. Returns null if invalid or > 2 decimals. */
export function parsePaise(input: string): number | null {
  const s = input.replace(/[,\s₹]/g, "");
  if (s === "") return 0;
  const m = /^(-?)(\d*)(?:\.(\d{0,2}))?$/.exec(s);
  if (!m || (m[2] === "" && !m[3])) return null;
  const v = Number(m[2] || "0") * 100 + Number((m[3] || "").padEnd(2, "0"));
  if (!Number.isSafeInteger(v)) return null;
  return m[1] ? -v : v;
}

/** Indian digit grouping: 1234567.8 -> "12,34,567.80". */
export function fmt(paise: number, blankZero = false): string {
  if (paise === 0 && blankZero) return "";
  const neg = paise < 0;
  const abs = Math.abs(paise);
  const rupees = Math.floor(abs / 100).toString();
  const p = (abs % 100).toString().padStart(2, "0");
  const last3 = rupees.slice(-3);
  const rest = rupees.slice(0, -3).replace(/\B(?=(\d{2})+(?!\d))/g, ",");
  return `${neg ? "-" : ""}${rest ? rest + "," : ""}${last3}.${p}`;
}

/** Balance with Dr/Cr suffix (positive = Dr). */
export function drcr(paise: number): string {
  if (paise === 0) return "";
  return `${fmt(Math.abs(paise))} ${paise > 0 ? "Dr" : "Cr"}`;
}

const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/** "2024-04-01" -> "1-Apr-2024" */
export function showDate(iso: string): string {
  if (!/^\d{4}-\d{2}-\d{2}$/.test(iso)) return iso;
  const [y, m, d] = iso.split("-").map(Number);
  return `${d}-${MONTHS[m - 1]}-${y}`;
}

/**
 * Accept the forms accountants type: 2024-04-01, 1-4-24, 1/4/2024, 1.4.24, 1-Apr-2024,
 * or just a day ("15") meaning that day in the reference date's month.
 */
export function parseDate(input: string, reference?: string): string | null {
  const s = input.trim();
  let y: number, m: number, d: number;
  let mm: RegExpExecArray | null;
  if ((mm = /^(\d{4})-(\d{1,2})-(\d{1,2})$/.exec(s))) {
    [y, m, d] = [Number(mm[1]), Number(mm[2]), Number(mm[3])];
  } else if ((mm = /^(\d{1,2})[-/.](\w{1,3})[-/.](\d{2}|\d{4})$/.exec(s))) {
    d = Number(mm[1]);
    const mi = MONTHS.findIndex((x) => x.toLowerCase() === mm![2].toLowerCase());
    m = mi >= 0 ? mi + 1 : Number(mm[2]);
    y = Number(mm[3]);
    if (y < 100) y += 2000;
  } else if ((mm = /^(\d{1,2})$/.exec(s)) && reference) {
    [y, m] = reference.split("-").map(Number);
    d = Number(mm[1]);
  } else return null;
  const dt = new Date(Date.UTC(y, m - 1, d));
  if (isNaN(dt.getTime()) || dt.getUTCMonth() !== m - 1 || dt.getUTCDate() !== d) return null;
  return dt.toISOString().slice(0, 10);
}

export function todayIso(): string {
  const t = new Date();
  return new Date(Date.UTC(t.getFullYear(), t.getMonth(), t.getDate())).toISOString().slice(0, 10);
}

/** Last day of the financial year that starts on fyStart. */
export function fyEnd(fyStart: string): string {
  const [y, m, d] = fyStart.split("-").map(Number);
  return new Date(Date.UTC(y + 1, m - 1, d - 1)).toISOString().slice(0, 10);
}

/** Basis points <-> percent text ("18" / "2.5"). */
export function parseRate(input: string): number | null {
  const p = parsePaise(input); // same 2-decimal grammar
  return p === null || p < 0 || p > 10000 ? null : p;
}
export const showRate = (bp: number) => (bp / 100).toString();

export function toCsv(rows: (string | number)[][]): string {
  return rows.map((r) => r.map((c) => {
    const s = String(c);
    return /[",\n]/.test(s) ? `"${s.replace(/"/g, '""')}"` : s;
  }).join(",")).join("\r\n");
}

/** Quantities are integer thousandths of a unit. "12.5" -> 12500; null if invalid or > 3 decimals. */
export function parseQty(input: string): number | null {
  const s = input.replace(/[,\s]/g, "");
  if (s === "") return 0;
  const m = /^(-?)(\d*)(?:\.(\d{0,3}))?$/.exec(s);
  if (!m || (m[2] === "" && !m[3])) return null;
  const v = Number(m[2] || "0") * 1000 + Number((m[3] || "").padEnd(3, "0"));
  if (!Number.isSafeInteger(v)) return null;
  return m[1] ? -v : v;
}

/** 12500 -> "12.5", with the unit's decimals as the minimum shown. */
export function fmtQty(q: number, unit = "", decimals = 0): string {
  const neg = q < 0;
  const a = Math.abs(q);
  let frac = (a % 1000).toString().padStart(3, "0").replace(/0+$/, "");
  if (frac.length < decimals) frac = frac.padEnd(decimals, "0");
  const n = `${neg ? "-" : ""}${Math.floor(a / 1000)}${frac ? "." + frac : ""}`;
  return unit ? `${n} ${unit}` : n;
}

/** Value of qty (thousandths) at rate (paise/unit), rounded half away from zero — mirrors the Rust engine. */
export function lineAmount(qty: number, rate: number): number {
  const n = BigInt(Math.abs(qty)) * BigInt(rate);
  return Number((n * 2n + 1000n) / 2000n);
}

/** Parse a decimal into integer minor units with exactly `decimals` digits (e.g. "12.5", 2 -> 1250). null if invalid. */
export function parseMinor(input: string, decimals: number): number | null {
  const s = input.replace(/[,\s]/g, "");
  if (s === "") return 0;
  const m = new RegExp(`^(-?)(\\d*)(?:\\.(\\d{0,${decimals}}))?$`).exec(s);
  if (!m || (m[2] === "" && !m[3])) return null;
  const v = Number(m[2] || "0") * 10 ** decimals + Number((m[3] || "").padEnd(decimals, "0") || "0");
  if (!Number.isSafeInteger(v)) return null;
  return m[1] ? -v : v;
}

/** Plain decimal text for minor units: (1250, 2) -> "12.50". */
export function showMinor(v: number, decimals: number): string {
  const neg = v < 0, a = Math.abs(v), d = 10 ** decimals;
  return `${neg ? "-" : ""}${Math.floor(a / d)}${decimals ? "." + String(a % d).padStart(decimals, "0") : ""}`;
}

/** Same rule as the Rust engine: foreign minor units x rate(x10000) -> base paise, half away from zero. */
export function toBasePaise(fcMinor: number, rateE4: number, decimals: number): number {
  const num = BigInt(Math.abs(fcMinor)) * BigInt(rateE4) * 100n;
  const den = 10n ** BigInt(decimals) * 10000n;
  const q = num / den, r = num % den;
  const mag = r * 2n >= den ? q + 1n : q;
  return Number(fcMinor < 0 ? -mag : mag);
}
