// Voucher creation / alteration. Modes:
//  - Voucher mode: free Dr/Cr ledger lines (all types).
//  - Invoice mode (Sales, Purchase, Credit/Debit Note): party + lines; GST is computed by
//    the Rust engine on save (the preview mirrors its rounding). Lines are either stock
//    items (item invoice, Ctrl+H) or ledgers (accounting invoice).
//  - Stock Journal: items consumed/transferred out and produced/transferred in.
import { useEffect, useMemo, useRef, useState } from "react";
import { api, errText, Allocation, BankDetail, CostAlloc, Dispatch, NO_DISPATCH, SupplyKind, TXN_TYPES, VoucherInput } from "../api";
import { useApp } from "../context";
import { Picker, Option } from "../components/Picker";
import { formEnter, useFormKeys } from "../components/Form";
import { BillWise } from "./BillWise";
import { drcr, fmt, parseDate, parseMinor, parsePaise, parseQty, parseRate, showDate, showMinor, showRate, toBasePaise } from "../format";
import { ItemTable, ItemRow as StockRow, emptyItemRow, itemRowAmount } from "../components/ItemTable";
import { SHORTCUTS, Action, focusNext } from "../keyboard";
import { InvoicePrint, VoucherPrint } from "./InvoicePrint";
import { isUnder } from "./Masters";
import { LedgerForm } from "./Masters";

const INVOICE_TYPES = ["Sales", "Purchase", "Credit Note", "Debit Note"];
const CASH_BANK = ["Cash-in-Hand", "Bank Accounts", "Bank OD A/c"];
const TYPE_KEYS: [Action, string][] = [
  ["contra", "Contra"], ["payment", "Payment"], ["receipt", "Receipt"], ["journal", "Journal"],
  ["sales", "Sales"], ["purchase", "Purchase"], ["creditNote", "Credit Note"], ["debitNote", "Debit Note"], ["memorandum", "Memorandum"], ["stockJournal", "Stock Journal"],
];

/** `bills` is null until bill-wise details are entered (server then defaults to On Account). */
interface LineRow {
  ledger: number | null; dr: string; cr: string; bills: Allocation[] | null;
  /** Cost centre taking the whole line (P&L ledgers). `split` keeps multi-centre allocations made elsewhere. */
  cc: number | null; split: CostAlloc[] | null;
  /** Exchange rate text; Dr/Cr then hold foreign-currency amounts (foreign ledgers only). */
  rate: string;
}
interface ItemRow { ledger: number | null; taxable: string; rate: string }
const emptyLine = (): LineRow => ({ ledger: null, dr: "", cr: "", bills: null, cc: null, split: null, rate: "" });
const emptyItem = (): ItemRow => ({ ledger: null, taxable: "", rate: "" });
/** Payment, Receipt and Contra can be entered Tally-style: one Account plus particulars on the other side. */
const SINGLE = ["Payment", "Receipt", "Contra"];
const pSide = (b: string): "dr" | "cr" => (b === "Receipt" ? "cr" : "dr");
/** Split double-entry rows into the single Account plus its particulars, or null when they do not fit that shape. */
function fit(b: string, ls: LineRow[], hasCur: (l: number | null) => boolean): { account: number | null; rows: LineRow[] } | null {
  const ps = pSide(b), as = ps === "dr" ? "cr" : "dr";
  const filled = ls.filter((l) => l.ledger);
  const acc = filled.filter((l) => l[as] && !l[ps]);
  if (acc.length > 1) return null;
  const rows = filled.filter((l) => !acc.includes(l));
  if (rows.some((l) => l[as])) return null;
  const a = acc[0];
  if (a && (a.bills || a.cc || a.split || a.rate || hasCur(a.ledger))) return null;
  return { account: a?.ledger ?? null, rows };
}
/** Thousandths -> plain "12.5" for an editable field. */
const fmtQtyPlain = (q: number) => (q / 1000).toString();

/** Round n/d half away from zero, exact via BigInt. */
function divRound(n: bigint, d: bigint): number {
  const neg = n < 0n;
  const a = neg ? -n : n;
  const q = (a * 2n + d) / (2n * d);
  return Number(neg ? -q : q);
}

export function VoucherEntry({ typeId: initialType, voucherId, copyFrom, onDate }: { typeId: number; voucherId?: number; copyFrom?: number; onDate?: string }) {
  const app = useApp();
  const [typeId, setTypeId] = useState(initialType);
  const vtype = app.vtypes.find((t) => t.id === typeId);
  const base = vtype?.base_type ?? "Journal";
  const [invoiceMode, setInvoiceMode] = useState(INVOICE_TYPES.includes(base));
  const [number, setNumber] = useState("");
  const [date, setDate] = useState(showDate(onDate ?? app.vDate));
  const [reference, setReference] = useState("");
  const [narration, setNarration] = useState("");
  const [optional, setOptional] = useState(false);
  const [postDated, setPostDated] = useState(false);
  const [bank, setBank] = useState<BankDetail>({ txn_type: "Cheque", inst_no: "", inst_date: null, bank_name: "" });
  const [dispatch, setDispatch] = useState<Dispatch>(NO_DISPATCH);
  const [bankOn, setBankOn] = useState(false); // a saved allocation exists or the bank block was filled
  const [lines, setLines] = useState<LineRow[]>([emptyLine()]);
  const [party, setParty] = useState<number | null>(null);
  const [pos, setPos] = useState("");
  const [rcm, setRcm] = useState(false);
  const [supplyKind, setSupplyKind] = useState<SupplyKind>("Regular");
  const zeroRated = supplyKind !== "Regular";
  const lut = supplyKind === "ExportLut" || supplyKind === "SezLut";
  const [items, setItems] = useState<ItemRow[]>([emptyItem()]);
  const [itemMode, setItemMode] = useState(INVOICE_TYPES.includes(base) && app.inv.items.length > 0);
  const [stockRows, setStockRows] = useState<StockRow[]>([emptyItemRow()]);
  const [stockLedger, setStockLedger] = useState<number | null>(null);
  const [sjOut, setSjOut] = useState<StockRow[]>([emptyItemRow()]);
  const [sjIn, setSjIn] = useState<StockRow[]>([emptyItemRow()]);
  const isSJ = base === "Stock Journal";
  const [cancelled, setCancelled] = useState(false);
  const [dirty, setDirty] = useState(false);
  const [states, setStates] = useState<[string, string][]>([]);
  const rootRef = useRef<HTMLDivElement>(null);
  const [formKey, setFormKey] = useState(0);
  const [entry, setEntry] = useState<"single" | "double">(SINGLE.includes(base) ? "single" : "double");
  const [account, setAccount] = useState<number | null>(null);
  const [balance, setBalance] = useState<string>("");
  const accountMode = entry === "single" && SINGLE.includes(base);
  const isBankLedger = (id: number | null) => { const l = app.ledgers.find((x) => x.id === id); return !!l && isUnder(app.groups, l.group_id, ["Bank Accounts"]); };
  const ps = pSide(base);

  useEffect(() => { api.gstStates().then(setStates); }, []);
  useEffect(() => {
    if (voucherId) return;
    setInvoiceMode(INVOICE_TYPES.includes(base));
    setItemMode(INVOICE_TYPES.includes(base) && app.inv.items.length > 0);
    // Default the sales/purchase ledger when there is exactly one candidate.
    const root = base === "Purchase" || base === "Debit Note" ? "Purchase Accounts" : "Sales Accounts";
    const cands = app.ledgers.filter((l) => isUnder(app.groups, l.group_id, [root]));
    setStockLedger(cands.length === 1 ? cands[0].id : null);
  }, [base, voucherId]);

  // Load for alteration
  useEffect(() => {
    const loadId = voucherId ?? copyFrom;
    if (!loadId) return;
    api.voucher(loadId).then((v) => {
      setTypeId(v.voucher_type_id);
      setNumber(copyFrom ? "" : v.number); // a duplicate gets the next number
      setDate(showDate(v.date));
      setReference(v.reference);
      setNarration(v.narration);
      setOptional(v.extra.optional); setPostDated(v.extra.post_dated);
      if (v.extra.bank) { setBank(v.extra.bank); setBankOn(true); }
      setDispatch(v.extra.dispatch ?? NO_DISPATCH);
      setCancelled(copyFrom ? false : v.cancelled);
      setInvoiceMode(v.is_invoice);
      const toRow = (st: typeof v.stock[number], gstBp?: number): StockRow => ({
        item: st.item_id, godown: st.godown_id, qty: fmtQtyPlain(Math.abs(st.qty)), rate: fmt(st.rate), gst: gstBp === undefined ? "" : showRate(gstBp),
      });
      if (v.base_type === "Stock Journal") {
        setSjOut([...v.stock.filter((x) => x.qty < 0).map((x) => toRow(x)), emptyItemRow()]);
        setSjIn([...v.stock.filter((x) => x.qty > 0).map((x) => toRow(x)), emptyItemRow()]);
      } else if (v.is_invoice) {
        setParty(v.party_ledger_id);
        setPos(v.place_of_supply);
        setRcm(v.reverse_charge);
        setSupplyKind(v.supply_kind);
        const n = v.stock.length;
        setItemMode(n > 0);
        if (n > 0) {
          // The first n GST lines belong to the item lines, in order.
          setStockRows([...v.stock.map((x, i) => toRow(x, v.gst[i]?.rate_bp)), emptyItemRow()]);
          setStockLedger(v.stock[0].ledger_id);
        }
        setItems([...v.gst.slice(n).map((g) => ({ ledger: g.ledger_id, taxable: fmt(g.taxable), rate: showRate(g.rate_bp) })), emptyItem()]);
      } else {
        const rows = v.lines.map((l, i): LineRow => {
          const fx = v.forex.find((f) => f.line === i);
          const cid = app.ledgers.find((x) => x.id === l.ledger_id)?.currency_id;
          const dec = app.currencies.find((c) => c.id === cid)?.decimals ?? 2;
          const shown = (n: number) => (fx ? showMinor(Math.abs(n), dec) : fmt(Math.abs(n)));
          const a = fx ? fx.amount : l.amount;
          const allocs = v.cost.filter((c) => c.line === i);
          return {
            ledger: l.ledger_id, dr: a > 0 ? shown(a) : "", cr: a < 0 ? shown(a) : "",
            bills: copyFrom ? null : v.bills.find((b) => b.line === i)?.allocations ?? null, // bill references are not copied
            cc: allocs.length === 1 ? allocs[0].cost_centre_id : null, split: allocs.length > 1 ? allocs : null,
            rate: fx ? showMinor(fx.rate_e4, 4) : "",
          };
        });
        const f = SINGLE.includes(v.base_type) ? fit(v.base_type, rows, (id) => !!curOf(id)) : null;
        if (f) { setEntry("single"); setAccount(f.account); setLines([...f.rows, emptyLine()]); }
        else { setEntry("double"); setLines([...rows, emptyLine()]); }
      }
    }).catch((e) => app.notify(errText(e), "error"));
  }, [voucherId, copyFrom]);

  const bankInvolved = ["Payment", "Receipt", "Contra"].includes(base) && ((accountMode && isBankLedger(account)) || lines.some((l) => isBankLedger(l.ledger)));

  const ledgerOpts = (filter: (groupId: number) => boolean): Option[] =>
    app.ledgers.filter((l) => filter(l.group_id)).map((l) => ({ id: l.id, name: l.name, hint: l.group_name }));
  const lineOptions = useMemo(() => ledgerOpts((g) => base !== "Contra" || isUnder(app.groups, g, CASH_BANK)), [app.ledgers, app.groups, base]);
  const partyOptions = useMemo(() => ledgerOpts((g) => isUnder(app.groups, g, ["Sundry Debtors", "Sundry Creditors", ...CASH_BANK])), [app.ledgers, app.groups]);
  const itemOptions = useMemo(() => ledgerOpts((g) => {
    const n = app.groups.find((x) => x.id === g);
    return !!n && (n.nature === "Income" || n.nature === "Expenses" || isUnder(app.groups, g, ["Fixed Assets"]));
  }), [app.ledgers, app.groups]);

  // ---- totals -------------------------------------------------------------
  const amt = (s: string) => parsePaise(s) ?? 0;
  const curOf = (ledger: number | null) => {
    const cid = app.ledgers.find((x) => x.id === ledger)?.currency_id;
    return cid ? app.currencies.find((c) => c.id === cid) ?? null : null;
  };
  /** [debit, credit] in base-currency paise; foreign lines are converted at their rate. */
  const baseOf = (l: LineRow): [number, number] => {
    const cur = curOf(l.ledger);
    if (!cur) return [amt(l.dr), amt(l.cr)];
    const rate = parseMinor(l.rate, 4) ?? 0;
    return [toBasePaise(parseMinor(l.dr, cur.decimals) ?? 0, rate, cur.decimals), toBasePaise(parseMinor(l.cr, cur.decimals) ?? 0, rate, cur.decimals)];
  };
  const isPl = (ledger: number | null) => ["Income", "Expenses"].includes(app.groups.find((g) => g.id === app.ledgers.find((x) => x.id === ledger)?.group_id)?.nature ?? "");
  const showCc = app.costCentres.length > 0;
  const showFx = lines.some((l) => curOf(l.ledger));
  const totDr = lines.reduce((s, l) => s + baseOf(l)[0], 0);
  const totCr = lines.reduce((s, l) => s + baseOf(l)[1], 0);

  // Tally's "Current balance" under the Account field.
  useEffect(() => {
    if (!account || !accountMode) { setBalance(""); return; }
    const to = parseDate(date, app.vDate) ?? app.vDate;
    let live = true;
    api.ledgerReport(account, app.company?.books_from ?? to, to).then((r) => { if (live) setBalance(drcr(r.closing)); }).catch(() => { if (live) setBalance(""); });
    return () => { live = false; };
  }, [account, accountMode, date]);
  /** Single-entry rows: the Account line is the balancing side of the particulars. */
  const sideTotal = lines.reduce((sum, l) => sum + baseOf(l)[ps === "dr" ? 0 : 1], 0);
  const accountLine = (): LineRow => ({ ...emptyLine(), ledger: account, [ps === "dr" ? "cr" : "dr"]: sideTotal ? fmt(sideTotal) : "" });
  /** Convert the single-entry screen into double-entry rows (Tally's Change Mode). */
  const toDouble = (ls: LineRow[] = lines) => {
    const rows = ls.filter((l) => l.ledger);
    setLines([...(account ? [accountLine()] : []), ...rows, emptyLine()]);
    setEntry("double");
  };
  const toSingle = (b: string) => {
    const f = fit(b, lines, (id) => !!curOf(id));
    if (!f) return app.notify("These lines do not fit the single-entry layout", "error");
    setAccount(f.account); setLines([...f.rows, emptyLine()]); setEntry("single");
  };
  const changeMode = () => {
    if (!SINGLE.includes(base)) return;
    if (accountMode) toDouble(); else toSingle(base);
  };

  const companyState = app.company?.state_code ?? "";
  const partyLedger = app.ledgers.find((l) => l.id === party);
  const effectivePos = pos || (supplyKind === "ExportLut" || supplyKind === "ExportWithTax" ? "96" : "") || partyLedger?.state_code || companyState;
  const intra = effectivePos === companyState && !zeroRated;
  const taxLines = itemMode
    ? stockRows.filter((r) => r.item).map((r) => ({ taxable: fmt(itemRowAmount(r)), rate: r.gst }))
    : items.map((it) => ({ taxable: it.taxable, rate: it.rate }));
  const tax = taxLines.reduce((acc, it) => {
    const t = parsePaise(it.taxable) ?? 0, r = lut ? 0 : parseRate(it.rate) ?? 0;
    if (intra) {
      const half = divRound(BigInt(t) * BigInt(r), 20000n);
      acc.cgst += half; acc.sgst += half;
    } else acc.igst += divRound(BigInt(t) * BigInt(r), 10000n);
    acc.taxable += t;
    return acc;
  }, { taxable: 0, cgst: 0, sgst: 0, igst: 0 });
  // Under reverse charge the tax is the recipient's liability, not part of the invoice value.
  const invoiceTotal = tax.taxable + (rcm ? 0 : tax.cgst + tax.sgst + tax.igst);

  // ---- editing ------------------------------------------------------------
  const touch = () => setDirty(true);
  const setLine = (i: number, patch: Partial<LineRow>) => {
    touch();
    setLines((ls) => {
      // Changing the ledger or amount invalidates bill-wise details entered earlier.
      const stale = "ledger" in patch || "dr" in patch || "cr" in patch;
      const next = ls.map((l, j) => (j === i ? { ...l, ...(stale ? { bills: null } : {}), ...patch } : l));
      const row = next[i];
      if (patch.ledger && !row.dr && !row.cr && !accountMode) {
        // Prefill the balancing amount on the side that balances the voucher.
        const diff = next.reduce((s, l, j) => (j === i ? s : s + baseOf(l)[0] - baseOf(l)[1]), 0);
        // Foreign lines are entered in the foreign currency, so no balancing prefill for them.
        if (!curOf(patch.ledger)) { if (diff > 0) row.cr = fmt(diff); else if (diff < 0) row.dr = fmt(-diff); }
      }
      if (next[next.length - 1].ledger) next.push(emptyLine());
      return next;
    });
  };
  /** Prefill the exchange rate of a foreign-currency line from the rate master (latest on or before the voucher date). */
  const defaultRate = (i: number, ledger: number | null) => {
    const cur = curOf(ledger);
    const d = parseDate(date, app.vDate);
    if (!cur || !d) return;
    api.rateOn(cur.id!, d).then((r) => { if (r) setLine(i, { rate: showMinor(r, 4) }); }).catch(() => {});
  };
  const setItem = (i: number, patch: Partial<ItemRow>) => {
    touch();
    setItems((xs) => {
      const next = xs.map((x, j) => (j === i ? { ...x, ...patch } : x));
      if (next[next.length - 1].ledger) next.push(emptyItem());
      return next;
    });
  };
  const toNarration = () => rootRef.current?.querySelector<HTMLTextAreaElement>("textarea")?.focus();

  const createLedger = (typed: string, onSaved: (id: number) => void, defaultGroup?: string) =>
    app.push(<LedgerForm initialName={typed} onSaved={onSaved} defaultGroup={defaultGroup} />, "Ledger Creation");

  const reset = () => {
    setNumber(""); setReference(""); setNarration(""); setOptional(false); setPostDated(false); setBank({ txn_type: "Cheque", inst_no: "", inst_date: null, bank_name: "" }); setBankOn(false); setDispatch(NO_DISPATCH); setLines([emptyLine()]); setItems([emptyItem()]);
    setStockRows([emptyItemRow()]); setSjOut([emptyItemRow()]); setSjIn([emptyItemRow()]);
    setParty(null); setPos(""); setRcm(false); setSupplyKind("Regular"); setDirty(false); setFormKey((k) => k + 1);
  };

  const save = async () => {
    if (cancelled) return app.notify("Cancelled vouchers cannot be altered", "error");
    const d = parseDate(date, app.vDate);
    if (!d) return app.notify("Enter a valid date", "error");
    const input: VoucherInput = { id: voucherId ?? null, voucher_type_id: typeId, number, date: d, reference, narration, extra: { optional, post_dated: postDated, bank: null, dispatch: INVOICE_TYPES.includes(base) && Object.values(dispatch).some((x) => x.trim()) ? dispatch : null }, lines: [], invoice: null, bills: [], stock: [], cost: [], forex: [] };
    const stockLine = (r: StockRow, sign: number, withLedger: boolean) => {
      const q = parseQty(r.qty), rate = parsePaise(r.rate), g = r.gst ? parseRate(r.gst) : null;
      if (!q || q < 0 || rate === null || rate < 0 || (r.gst && g === null)) return null;
      return { item_id: r.item!, godown_id: r.godown, qty: sign * q, rate, ledger_id: withLedger ? stockLedger : null, gst_rate_bp: withLedger ? g : null };
    };
    if (isSJ) {
      for (const [rows, sign] of [[sjOut, -1], [sjIn, 1]] as [StockRow[], number][]) {
        for (const r of rows.filter((x) => x.item)) {
          const l = stockLine(r, sign, false);
          if (!l) return app.notify("Check quantity and rate on each item line", "error");
          input.stock.push(l);
        }
      }
    } else if (invoiceMode && itemMode) {
      if (!party) return app.notify("Select the party ledger", "error");
      if (!stockLedger) return app.notify(`Select the ${base === "Purchase" || base === "Debit Note" ? "purchase" : "sales"} ledger`, "error");
      for (const r of stockRows.filter((x) => x.item)) {
        const l = stockLine(r, 1, true);
        if (!l) return app.notify("Check quantity, rate and GST % on each item line", "error");
        input.stock.push(l);
      }
      input.invoice = { party_ledger_id: party, place_of_supply: pos, items: [], reverse_charge: rcm, supply_kind: supplyKind };
    } else if (invoiceMode) {
      if (!party) return app.notify("Select the party ledger", "error");
      const bad = items.find((it) => it.ledger && (parsePaise(it.taxable) === null || parseRate(it.rate) === null));
      if (bad) return app.notify("Check the taxable value and GST rate on each line", "error");
      input.invoice = {
        party_ledger_id: party,
        place_of_supply: pos,
        reverse_charge: rcm,
        supply_kind: supplyKind,
        items: items.filter((it) => it.ledger).map((it) => ({ ledger_id: it.ledger!, taxable: parsePaise(it.taxable)!, rate_bp: parseRate(it.rate)!, cess_bp: 0 })),
      };
    } else {
      if (accountMode) {
        if (!account) return app.notify("Select the account", "error");
        if (!sideTotal) return app.notify("Enter an amount", "error");
      }
      for (const l of (accountMode ? [accountLine(), ...lines] : lines).filter((x) => x.ledger)) {
        const idx = input.lines.length;
        const cur = curOf(l.ledger);
        let amount: number;
        if (cur) {
          const rate = parseMinor(l.rate, 4), dr = parseMinor(l.dr, cur.decimals), cr = parseMinor(l.cr, cur.decimals);
          if (dr === null || cr === null) return app.notify(`Invalid ${cur.symbol} amount (up to ${cur.decimals} decimals)`, "error");
          if (dr && cr) return app.notify("A line cannot have both debit and credit", "error");
          if (!rate || rate <= 0) return app.notify(`Enter the ${cur.symbol} exchange rate for ${app.ledgers.find((x) => x.id === l.ledger)?.name}`, "error");
          const fc = dr - cr;
          amount = toBasePaise(fc, rate, cur.decimals);
          input.forex.push({ line: idx, amount: fc, rate_e4: rate });
        } else {
          const dr = parsePaise(l.dr), cr = parsePaise(l.cr);
          if (dr === null || cr === null) return app.notify("Invalid amount", "error");
          if (dr && cr) return app.notify("A line cannot have both debit and credit", "error");
          amount = dr - cr;
        }
        if (l.bills) input.bills.push({ line: idx, allocations: l.bills });
        if (l.split) input.cost.push(...l.split.map((a) => ({ ...a, line: idx })));
        else if (l.cc) input.cost.push({ line: idx, cost_centre_id: l.cc, amount });
        input.lines.push({ ledger_id: l.ledger!, amount });
      }
    }
    if (bankInvolved && (bank.inst_no.trim() || bank.inst_date || bank.bank_name.trim() || bankOn || postDated)) {
      const id = bank.inst_date ? parseDate(bank.inst_date, app.vDate) : null;
      if (bank.inst_date && !id) return app.notify("Enter a valid instrument date", "error");
      input.extra.bank = { ...bank, inst_date: id };
    }
    try {
      await api.saveVoucher(input);
      app.setVDate(d);
      if (voucherId) {
        app.notify("Voucher altered");
        app.pop();
      } else {
        app.notify(`${vtype?.name} voucher saved`);
        reset();
        await app.reload(); // refresh next numbers
      }
    } catch (e) {
      app.notify(errText(e), "error");
    }
  };

  const typeKeys: Record<string, () => void> = {};
  for (const [a, n] of TYPE_KEYS) {
    typeKeys[SHORTCUTS[a]] = () => {
      if (voucherId) return app.notify("Voucher type cannot change during alteration", "error");
      const t = app.vtypes.find((v) => v.name === n);
      if (!t) return;
      const nb = t.base_type;
      if (accountMode) {
        if (!SINGLE.includes(nb)) toDouble();
        else if (pSide(nb) !== ps) setLines((ls) => ls.map((l) => ({ ...l, dr: l.cr, cr: l.dr })));
      } else if (SINGLE.includes(nb) && lines.every((l) => !l.ledger)) { setEntry("single"); setAccount(null); }
      else if (SINGLE.includes(nb)) { const f = fit(nb, lines, (id) => !!curOf(id)); if (f) { setAccount(f.account); setLines([...f.rows, emptyLine()]); setEntry("single"); } }
      setTypeId(t.id); setFormKey((k) => k + 1);
    };
  }
  /** Enter on a filled amount of a bill-wise ledger opens Bill-wise Details (Tally behaviour). */
  const openBills = (input: HTMLElement): boolean => {
    const i = Number(input.dataset.line);
    const row = lines[i];
    const ledger = app.ledgers.find((l) => l.id === row?.ledger);
    const amount = (parsePaise(row?.dr ?? "") ?? 0) - (parsePaise(row?.cr ?? "") ?? 0);
    if (!ledger?.bill_wise || !amount || !(parsePaise((input as HTMLInputElement).value) ?? 0)) return false;
    const d = parseDate(date, app.vDate) ?? app.vDate;
    const vno = number || (vtype ? `${vtype.prefix}${vtype.next_number}${vtype.suffix}` : "");
    app.push(
      <BillWise ledgerId={ledger.id} ledgerName={ledger.name} amount={amount} date={d} voucherId={voucherId ?? null}
        voucherNumber={vno} initial={row.bills}
        raisesBill={amount > 0 ? isUnder(app.groups, ledger.group_id, ["Sundry Debtors"]) : isUnder(app.groups, ledger.group_id, ["Sundry Creditors"])}
        onDone={(allocs) => {
          setLines((ls) => ls.map((l, j) => (j === i ? { ...l, bills: allocs } : l)));
          // Continue on the next row once this screen is back in front.
          setTimeout(() => {
            const cr = input.closest("tr")?.querySelectorAll<HTMLElement>("input")[2] ?? input;
            focusNext(cr);
          }, 60);
        }} />,
      "Bill-wise Details",
    );
    return true;
  };

  const acceptPrompt = () => { app.confirm("Accept?").then((ok) => { if (ok) save(); }); };
  useFormKeys(save, {
    Enter: (e) => {
      const t = e.target as HTMLElement;
      if (t.dataset.line !== undefined && openBills(t)) return;
      return formEnter(e, acceptPrompt);
    },
    ...typeKeys,
    "Ctrl+L": () => { setOptional((o) => !o); touch(); },
    "Ctrl+T": () => { if (!bankInvolved) return app.notify("Post-dated applies to a bank voucher (use a bank ledger)", "error"); setPostDated((o) => !o); touch(); },
    "Ctrl+V": () => { if (INVOICE_TYPES.includes(base) && !voucherId) setInvoiceMode((m) => !m); },
    "Ctrl+H": () => { if (invoiceMode) { if (!voucherId) { setItemMode((m) => !m); setFormKey((k) => k + 1); } } else changeMode(); },
    [SHORTCUTS.date]: async () => {
      const v = await app.prompt("Voucher date", date);
      if (v !== null) { const d = parseDate(v, app.vDate); if (d) setDate(showDate(d)); else app.notify("Invalid date", "error"); }
    },
    "Alt+P": () => { if (voucherId && invoiceMode) app.push(<InvoicePrint voucherId={voucherId} />, "Invoice Print"); else if (voucherId) app.push(<VoucherPrint voucherId={voucherId} />, "Voucher Print"); else app.notify("Open a saved voucher to print it", "error"); },
    [SHORTCUTS.cancelVoucher]: async () => {
      if (!voucherId || cancelled) return;
      const reason = await app.prompt("Cancel this voucher? Reason (kept in the audit log):", "");
      if (reason === null) return;
      try { await api.cancelVoucher(voucherId, reason); app.notify("Voucher cancelled"); app.pop(); } catch (e) { app.notify(errText(e), "error"); }
    },
    [SHORTCUTS.back]: async () => {
      if (!dirty || (await app.confirm("Quit without saving?"))) app.pop();
    },
  });

  const nextNo = vtype ? `${vtype.prefix}${vtype.next_number}${vtype.suffix}` : "";
  const posName = states.find(([c]) => c === effectivePos)?.[1] ?? "";

  return (
    <div className={`voucher vt-${base.toLowerCase().replace(/ /g, "-")} ${cancelled ? "cancelled" : ""}`} data-form data-pside={accountMode ? ps : ""} ref={rootRef} key={formKey}>
      <div className="v-head">
        <span className="v-type">{vtype?.name ?? "Voucher"}</span>
        <label className="v-no">No. <input value={number} placeholder={voucherId ? "" : `${nextNo} (auto)`} onChange={(e) => { setNumber(e.target.value); touch(); }} /></label>
        <label className="v-ref">Ref <input value={reference} onChange={(e) => { setReference(e.target.value); touch(); }} /></label>
        <label className="v-date">Date <input value={date} onChange={(e) => { setDate(e.target.value); touch(); }} onBlur={() => { const d = parseDate(date, app.vDate); if (d) setDate(showDate(d)); }} />
          <span className="v-wd">{(() => { const d = parseDate(date, app.vDate); return d ? new Date(`${d}T00:00:00`).toLocaleDateString("en-GB", { weekday: "long" }) : ""; })()}</span>
        </label>
        {cancelled && <span className="badge-cancel">CANCELLED</span>}
      </div>

      {isSJ ? (
        <div className="sj">
          <h3 className="sj-head">Source (consumption / transfer out)</h3>
          <ItemTable rows={sjOut} setRows={setSjOut} showGst={false} autoFocus touch={touch}
            onLeave={() => rootRef.current?.querySelector<HTMLInputElement>(".sj-in .picker input")?.focus()} />
          <h3 className="sj-head">Destination (production / transfer in)</h3>
          <div className="sj-in"><ItemTable rows={sjIn} setRows={setSjIn} showGst={false} touch={touch} onLeave={toNarration} /></div>
        </div>
      ) : invoiceMode ? (
        <>
          <div className="v-party">
            <label><span className="lbl">Party A/c name</span><span className="colon">:</span>
              <Picker autoFocus title="List of Ledger Accounts" options={partyOptions} value={party}
                onChange={(id) => { setParty(id); touch(); }}
                onCreate={(t) => createLedger(t, setParty, base === "Sales" || base === "Debit Note" ? "Sundry Debtors" : "Sundry Creditors")} />
            </label>
            {partyLedger && <span className="muted small">{partyLedger.gstin ? `GSTIN ${partyLedger.gstin}` : "Unregistered"}</span>}
            <label><span className="lbl">Place of supply</span><span className="colon">:</span>
              <select value={pos} onChange={(e) => { setPos(e.target.value); touch(); }}>
                <option value="">{posName ? `${posName} (party)` : "Same as company"}</option>
                {states.map(([c, n]) => <option key={c} value={c}>{n} ({c})</option>)}
              </select>
            </label>
            <span className="tag">{lut ? "Zero-rated · no tax (LUT/bond)" : intra ? "Intra-state · CGST + SGST" : "Inter-state · IGST"}{rcm ? " · reverse charge" : ""}</span>
          </div>
          <div className="v-party">
            <label><span className="lbl">Reverse charge</span><span className="colon">:</span>
              <select value={rcm ? "Yes" : "No"} disabled={zeroRated} onChange={(e) => { setRcm(e.target.value === "Yes"); touch(); }}>
                <option>No</option><option>Yes</option>
              </select>
            </label>
            {(base === "Sales" || base === "Credit Note") && (
              <label><span className="lbl">Supply type</span><span className="colon">:</span>
                <select value={supplyKind} onChange={(e) => { setSupplyKind(e.target.value as SupplyKind); if (e.target.value !== "Regular") setRcm(false); touch(); }}>
                  <option value="Regular">Regular</option>
                  <option value="ExportWithTax">Export – with IGST</option>
                  <option value="ExportLut">Export – under LUT/bond</option>
                  <option value="SezWithTax">SEZ – with IGST</option>
                  <option value="SezLut">SEZ – under LUT/bond</option>
                </select>
              </label>
            )}
            {rcm && <span className="muted small">Tax is payable by the recipient; it is shown for the GST registers but not charged on the invoice.</span>}
          </div>
          {itemMode && (
            <div className="v-party">
              <label><span className="lbl">{base === "Purchase" || base === "Debit Note" ? "Purchase ledger" : "Sales ledger"}</span><span className="colon">:</span>
                <Picker title="List of Ledger Accounts" options={itemOptions} value={stockLedger} onChange={(id) => { setStockLedger(id); touch(); }}
                  onCreate={(t) => createLedger(t, setStockLedger, base === "Purchase" || base === "Debit Note" ? "Purchase Accounts" : "Sales Accounts")} />
              </label>
            </div>
          )}
          {itemMode ? (
            <ItemTable rows={stockRows} setRows={setStockRows} showGst touch={touch} onLeave={toNarration}
              resolveRate={(id) => api.gstRateForItem(id, parseDate(date, app.vDate) ?? app.vDate).then(([r]) => r)}
              extra={(r) => {
                const t = itemRowAmount(r), rt = parseRate(r.gst) ?? 0;
                return fmt(lut ? 0 : intra ? 2 * divRound(BigInt(t) * BigInt(rt), 20000n) : divRound(BigInt(t) * BigInt(rt), 10000n));
              }} />
          ) : (
          <table className="v-lines">
            <thead><tr><th>Particulars (ledger)</th><th className="num">Taxable value</th><th className="num">GST %</th><th className="num">Tax</th></tr></thead>
            <tbody>
              {items.map((it, i) => {
                const t = parsePaise(it.taxable) ?? 0, r = parseRate(it.rate) ?? 0;
                const lineTax = lut ? 0 : intra ? 2 * divRound(BigInt(t) * BigInt(r), 20000n) : divRound(BigInt(t) * BigInt(r), 10000n);
                return (
                  <tr key={i}>
                    <td><Picker title="List of Ledger Accounts" options={itemOptions} value={it.ledger} allowEmpty
                      onChange={(id) => setItem(i, { ledger: id })} onEmptyEnter={toNarration}
                      onCreate={(t) => createLedger(t, (id) => setItem(i, { ledger: id }), base === "Purchase" || base === "Debit Note" ? "Purchase Accounts" : "Sales Accounts")} /></td>
                    <td><input className="num" value={it.taxable} onChange={(e) => setItem(i, { taxable: e.target.value })} disabled={!it.ledger} /></td>
                    <td><input className="num rate" value={it.rate} onChange={(e) => setItem(i, { rate: e.target.value })} disabled={!it.ledger} /></td>
                    <td className="num">{it.ledger ? fmt(lineTax) : ""}</td>
                  </tr>
                );
              })}
            </tbody>
          </table>
          )}
          <div className="v-taxes">
            {intra ? <><span>CGST {fmt(tax.cgst)}</span><span>SGST {fmt(tax.sgst)}</span></> : <span>IGST {fmt(tax.igst)}</span>}
            <span className="v-total">Total {fmt(invoiceTotal)}</span>
          </div>
        </>
      ) : accountMode ? (
        <>
          <div className="v-account">
            <label><span className="lbl">Account</span><span className="colon">:</span>
              <Picker autoFocus title="List of Ledger Accounts" options={lineOptions} value={account} allowEmpty
                onChange={(id) => { setAccount(id); touch(); }}
                onCreate={(t) => createLedger(t, setAccount)} />
            </label>
            <div className="v-bal"><span className="lbl">Current balance</span><span className="colon">:</span><span className="bal">{balance}</span></div>
          </div>
          <table className="v-lines single">
            <thead><tr><th>Particulars</th>{showFx && <th className="num">Rate (₹)</th>}{showCc && <th>Cost centre</th>}<th className="num">Amount</th></tr></thead>
            <tbody>
              {lines.map((l, i) => (
                <tr key={i}>
                  <td><span className="dc">{l.ledger ? (ps === "dr" ? "Dr" : "Cr") : ""}</span>
                    <Picker title="List of Ledger Accounts" options={lineOptions} value={l.ledger} allowEmpty
                      onChange={(id) => { setLine(i, { ledger: id }); defaultRate(i, id); }} onEmptyEnter={toNarration}
                      onCreate={(t) => createLedger(t, (id) => setLine(i, { ledger: id }))} /></td>
                  {showFx && <td>{curOf(l.ledger) && <><input className="num rate" value={l.rate} onChange={(e) => setLine(i, { rate: e.target.value })} placeholder={curOf(l.ledger)!.symbol} /><div className="muted small">= {fmt(baseOf(l)[0] || baseOf(l)[1])}</div></>}</td>}
                  {showCc && (
                    <td>{l.split ? <span className="muted small">split × {l.split.length}</span> : (
                      <select value={l.cc ?? ""} disabled={!l.ledger || !isPl(l.ledger)} onChange={(e) => setLine(i, { cc: e.target.value ? Number(e.target.value) : null })}>
                        <option value="">—</option>
                        {app.costCentres.map((c) => <option key={c.id} value={c.id}>{c.name}</option>)}
                      </select>
                    )}</td>
                  )}
                  <td>
                    <input className="num" data-line={i} value={l[ps]} onChange={(e) => setLine(i, { [ps]: e.target.value })} disabled={!l.ledger} />
                    {l.bills && <div className="bill-tags">{l.bills.map((b, k) => <span key={k}>{b.ref_type === "OnAccount" ? "On Account" : `${b.ref_type === "Agst" ? "Agst" : b.ref_type === "New" ? "New" : "Adv"} ${b.name}`} {fmt(Math.abs(b.amount))}</span>)}</div>}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
          <div className="v-sumrow"><span>{sideTotal ? fmt(sideTotal) : ""}</span></div>
        </>
      ) : (
        <table className="v-lines">
          <thead><tr><th>Particulars</th><th className="num">Debit</th><th className="num">Credit</th>{showFx && <th className="num">Rate (₹)</th>}{showCc && <th>Cost centre</th>}</tr></thead>
          <tbody>
            {lines.map((l, i) => (
              <tr key={i}>
                <td className="jr"><span className="dc">{l.ledger ? (l.cr && !l.dr ? "To" : "By") : ""}</span><Picker autoFocus={i === 0} title="List of Ledger Accounts" options={lineOptions} value={l.ledger} allowEmpty
                  onChange={(id) => { setLine(i, { ledger: id }); defaultRate(i, id); }} onEmptyEnter={toNarration}
                  onCreate={(t) => createLedger(t, (id) => setLine(i, { ledger: id }))} /></td>
                <td><input className="num" data-line={i} value={l.dr} onChange={(e) => setLine(i, { dr: e.target.value })} disabled={!l.ledger} /></td>
                <td>
                  <input className="num" data-line={i} value={l.cr} onChange={(e) => setLine(i, { cr: e.target.value })} disabled={!l.ledger} />
                  {l.bills && <div className="bill-tags">{l.bills.map((b, k) => <span key={k}>{b.ref_type === "OnAccount" ? "On Account" : `${b.ref_type === "Agst" ? "Agst" : b.ref_type === "New" ? "New" : "Adv"} ${b.name}`} {fmt(Math.abs(b.amount))}</span>)}</div>}
                </td>
                {showFx && (
                  <td>{curOf(l.ledger) && <><input className="num rate" value={l.rate} onChange={(e) => setLine(i, { rate: e.target.value })} placeholder={curOf(l.ledger)!.symbol} /><div className="muted small">= {fmt(baseOf(l)[0] || baseOf(l)[1])}</div></>}</td>
                )}
                {showCc && (
                  <td>{l.split ? <span className="muted small">split × {l.split.length}</span> : (
                    <select value={l.cc ?? ""} disabled={!l.ledger || !isPl(l.ledger)} onChange={(e) => setLine(i, { cc: e.target.value ? Number(e.target.value) : null })}>
                      <option value="">—</option>
                      {app.costCentres.map((c) => <option key={c.id} value={c.id}>{c.name}</option>)}
                    </select>
                  )}</td>
                )}
              </tr>
            ))}
          </tbody>
          <tfoot>
            <tr className={totDr !== totCr ? "unbalanced" : ""}><td>Total{totDr !== totCr && <span className="warn-inline"> — difference {fmt(Math.abs(totDr - totCr))}</span>}</td><td className="num">{fmt(totDr)}</td><td className="num">{fmt(totCr)}</td>{showFx && <td />}{showCc && <td />}</tr>
          </tfoot>
        </table>
      )}

      {INVOICE_TYPES.includes(base) && (
        <fieldset className="v-bank v-dispatch">
          <legend>Dispatch Details</legend>
          {([["delivery_note", "Delivery Note No."], ["dispatch_doc", "Dispatch Doc No."], ["dispatch_through", "Dispatched through"], ["destination", "Destination"], ["vehicle_no", "Motor Vehicle No."], ["order_no", "Order No."], ["terms", "Terms of Delivery"]] as [keyof Dispatch, string][]).map(([k, label]) => (
            <label key={k}><span className="lbl">{label}</span><span className="colon">:</span>
              <input value={dispatch[k]} maxLength={60} onChange={(e) => { setDispatch({ ...dispatch, [k]: e.target.value }); touch(); }} /></label>
          ))}
        </fieldset>
      )}
      {bankInvolved && (
        <fieldset className="v-bank">
          <legend>Bank Allocations</legend>
          <label><span className="lbl">Transaction Type</span><span className="colon">:</span>
            <Picker title="Transaction Type" options={TXN_TYPES.map((t, i) => ({ id: i, name: t }))} value={TXN_TYPES.indexOf(bank.txn_type)}
              onChange={(i) => { if (i !== null) { setBank({ ...bank, txn_type: TXN_TYPES[i] }); setBankOn(true); touch(); } }} />
          </label>
          <label><span className="lbl">Inst. No.</span><span className="colon">:</span>
            <input value={bank.inst_no} maxLength={30} onChange={(e) => { setBank({ ...bank, inst_no: e.target.value }); setBankOn(true); touch(); }} /></label>
          <label><span className="lbl">Inst. Date</span><span className="colon">:</span>
            <input value={bank.inst_date ?? ""} onChange={(e) => { setBank({ ...bank, inst_date: e.target.value }); setBankOn(true); touch(); }}
              onBlur={() => { const d = bank.inst_date ? parseDate(bank.inst_date, app.vDate) : null; if (d) setBank({ ...bank, inst_date: showDate(d) }); }} /></label>
          <label><span className="lbl">Bank Name</span><span className="colon">:</span>
            <input value={bank.bank_name} maxLength={60} onChange={(e) => { setBank({ ...bank, bank_name: e.target.value }); setBankOn(true); touch(); }} /></label>
        </fieldset>
      )}
      {(optional || postDated) && <p className="v-flags">{optional && <b>Optional voucher: not counted in the books. </b>}{postDated && <b>Post-dated voucher.</b>}</p>}
      <label className="v-narr">Narration:
        <textarea rows={2} value={narration} onChange={(e) => { setNarration(e.target.value); touch(); }}
          onKeyDown={(e) => { if (e.key === "Enter" && !e.shiftKey) { e.preventDefault(); app.confirm("Accept?").then((ok) => { if (ok) save(); }); } }} />
      </label>
      <p className="muted small">
        Enter next field · Ctrl+A accept · Alt+C create ledger · F2 date · F4–F9 change type · Ctrl+H single/double entry · Ctrl+L optional · Ctrl+T post-dated
        {INVOICE_TYPES.includes(base) && !voucherId && " · Ctrl+V invoice/voucher mode"}
        {invoiceMode && !voucherId && " · Ctrl+H item/accounting invoice"}
        {voucherId && " · Alt+P print"}{voucherId && !cancelled && " · Alt+X cancel voucher"} · Esc quit
      </p>
    </div>
  );
}
