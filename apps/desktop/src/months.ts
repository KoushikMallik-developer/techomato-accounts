// Calendar months inside a period, each clipped to the period's own ends (max 24).
const NAMES = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
const iso = (y: number, m: number, d: number) => `${y}-${String(m).padStart(2, "0")}-${String(d).padStart(2, "0")}`;

export function monthRanges(periodFrom: string, periodTo: string): { label: string; from: string; to: string }[] {
  let y = +periodFrom.slice(0, 4), m = +periodFrom.slice(5, 7);
  const out: { label: string; from: string; to: string }[] = [];
  for (let i = 0; i < 24 && iso(y, m, 1) <= periodTo; i++) {
    const first = iso(y, m, 1), last = iso(y, m, new Date(y, m, 0).getDate());
    out.push({ label: `${NAMES[m - 1]} ${y}`, from: first < periodFrom ? periodFrom : first, to: last > periodTo ? periodTo : last });
    if (++m > 12) { m = 1; y++; }
  }
  return out;
}
