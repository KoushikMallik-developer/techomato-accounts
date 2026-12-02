import { ReactNode, useCallback, useEffect, useMemo, useRef, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { api, CompanyInfo, Group, Ledger, Perm, Session, VoucherType } from "./api";
import { Ctx, AppCtx, Period, ScreenActive } from "./context";
import { bind, SHORTCUTS, useKeys, Action } from "./keyboard";
import { fyEnd, parseDate, showDate, todayIso } from "./format";
import { Confirm, Prompt } from "./components/Modal";
import { ErrorBoundary } from "./components/ErrorBoundary";
import { Startup } from "./screens/Startup";
import { VoucherEntry } from "./screens/VoucherEntry";
import { Help } from "./screens/Help";
import { CompanyForm } from "./screens/CompanyForm";
import { Configuration } from "./screens/Configuration";
import { Gateway } from "./screens/Gateway";
import { VoucherTypeList } from "./screens/VoucherTypes";
import { RightPanel, BottomBar, kindOf } from "./components/KeyPanel";
import { CompanyMenu, DataMenu, ImportMenu } from "./screens/TopMenus";
import { Login } from "./screens/Login";

/** Keeps a screen mounted while covered, and returns focus to its last field on return. */
function ScreenHost({ visible, active, children }: { visible: boolean; active: boolean; children: ReactNode }) {
  const ref = useRef<HTMLElement>(null);
  const lastFocus = useRef<HTMLElement | null>(null);
  useEffect(() => {
    const el = ref.current!;
    const track = (ev: FocusEvent) => { lastFocus.current = ev.target as HTMLElement; };
    el.addEventListener("focusin", track);
    return () => el.removeEventListener("focusin", track);
  }, []);
  useEffect(() => {
    if (!visible) return;
    const f = lastFocus.current;
    if (f?.isConnected && document.activeElement !== f) setTimeout(() => f.focus(), 0);
  }, [visible]);
  return (
    <section ref={ref} className="screen" hidden={!visible}>
      <ScreenActive.Provider value={active}><ErrorBoundary>{children}</ErrorBoundary></ScreenActive.Provider>
    </section>
  );
}

interface Entry { id: number; title: string; el: ReactNode }
let entryId = 1;

const VOUCHER_KEYS: [Action, string][] = [
  ["contra", "Contra"], ["payment", "Payment"], ["receipt", "Receipt"], ["journal", "Journal"],
  ["sales", "Sales"], ["purchase", "Purchase"], ["creditNote", "Credit Note"], ["debitNote", "Debit Note"],
  ["memorandum", "Memorandum"], ["stockJournal", "Stock Journal"],
];

export default function App() {
  const [stack, setStack] = useState<Entry[]>([]);
  const [company, setCompany] = useState<CompanyInfo | null>(null);
  const [session, setSession] = useState<Session | null>(null);
  const [period, setPeriod] = useState<Period>({ from: todayIso(), to: todayIso() });
  const [vDate, setVDate] = useState(todayIso());
  const [groups, setGroups] = useState<Group[]>([]);
  const [ledgers, setLedgers] = useState<Ledger[]>([]);
  const [vtypes, setVtypes] = useState<VoucherType[]>([]);
  const [inv, setInv] = useState<AppCtx["inv"]>({ items: [], godowns: [], units: [], groups: [] });
  const [costCentres, setCostCentres] = useState<AppCtx["costCentres"]>([]);
  const [currencies, setCurrencies] = useState<AppCtx["currencies"]>([]);
  const [modal, setModal] = useState<ReactNode>(null);
  const [msg, setMsg] = useState<{ text: string; kind: "ok" | "error" } | null>(null);
  const msgTimer = useRef<number>();

  const push = useCallback((el: ReactNode, title: string) => setStack((s) => [...s, { id: entryId++, title, el }]), []);
  const pop = useCallback(() => setStack((s) => (s.length > 1 ? s.slice(0, -1) : s)), []);
  const reset = useCallback((el: ReactNode, title: string) => setStack([{ id: entryId++, title, el }]), []);

  const reload = useCallback(async () => {
    const [g, l, t, items, godowns, units, sgroups, cc, cur] = await Promise.all([
      api.groups(), api.ledgers(), api.voucherTypes(), api.stockItems(), api.godowns(), api.units(), api.stockGroups(), api.costCentres(), api.currencies(),
    ]);
    setCostCentres(cc);
    setCurrencies(cur);
    setGroups(g);
    setLedgers(l);
    setVtypes(t);
    setInv({ items, godowns, units, groups: sgroups });
  }, []);

  const notify = useCallback((text: string, kind: "ok" | "error" = "ok") => {
    setMsg({ text, kind });
    window.clearTimeout(msgTimer.current);
    msgTimer.current = window.setTimeout(() => setMsg(null), kind === "error" ? 8000 : 3500);
  }, []);

  const confirm = useCallback((message: string) => new Promise<boolean>((res) => {
    setModal(<Confirm message={message} onDone={(ok) => { setModal(null); res(ok); }} />);
  }), []);
  const prompt = useCallback((message: string, initial = "") => new Promise<string | null>((res) => {
    setModal(<Prompt message={message} initial={initial} onDone={(v) => { setModal(null); res(v); }} />);
  }), []);

  const ctxCompany = useCallback((c: CompanyInfo | null) => {
    setCompany(c);
    if (c) {
      const to = fyEnd(c.fy_start);
      setPeriod({ from: c.fy_start, to });
      const t = todayIso();
      setVDate(t < c.books_from ? c.books_from : t > to ? to : t);
    }
  }, []);

  // UI hint only: the Rust store enforces every permission itself.
  const can = useCallback((p: Perm) => !!session?.permissions.includes(p), [session]);

  const enterCompany = useCallback(async (info: CompanyInfo, needsLogin: boolean) => {
    ctxCompany(info);
    setSession(null);
    if (needsLogin) {
      reset(<Login />, "Login");
      return;
    }
    setSession(await api.session());
    await reload();
    reset(<Gateway />, "Gateway of Techomato");
  }, [ctxCompany, reload, reset]);

  const ctx: AppCtx = useMemo(() => ({
    push, pop, reset, company, setCompany: ctxCompany, session, setSession, can, enterCompany,
    period, setPeriod, vDate, setVDate, groups, ledgers, vtypes, inv, costCentres, currencies, reload, confirm, prompt, notify,
  }), [push, pop, reset, company, ctxCompany, session, can, enterCompany, period, vDate, groups, ledgers, vtypes, inv, costCentres, currencies, reload, confirm, prompt, notify]);

  useEffect(() => { reset(<Startup />, "Select Company"); }, [reset]);

  const changePeriod = async () => {
    if (!company) return;
    const f = await prompt("Period from (e.g. 1-4-2025)", showDate(period.from));
    if (f === null) return;
    const t = await prompt("Period to", showDate(period.to));
    if (t === null) return;
    const from = parseDate(f), to = parseDate(t);
    if (!from || !to || from > to) return notify("Invalid period", "error");
    setPeriod({ from, to });
    notify(`Period set to ${showDate(from)} – ${showDate(to)}`);
  };

  const changeDate = async () => {
    if (!company) return;
    const v = await prompt("Current date", showDate(vDate));
    if (v === null) return;
    const d = parseDate(v, vDate);
    if (!d) return notify("Invalid date", "error");
    setVDate(d);
  };

  const openVoucher = (typeName: string) => {
    if (!company) return notify("Select a company first (F3)", "error");
    if (!session) return notify("Log in first", "error");
    if (!session.permissions.includes("VoucherCreate")) return notify("You are not allowed to create vouchers", "error");
    const t = vtypes.find((v) => v.name === typeName);
    if (t) push(<VoucherEntry typeId={t.id} />, "Voucher Creation");
  };

  const globals = bind({
    help: () => push(<Help />, "Help"),
    date: () => { changeDate(); },
    period: () => { changePeriod(); },
    company: () => push(<Startup />, "Select Company"),
    companyFeatures: () => { if (company) push(<CompanyForm mode="alter" />, "Company Alteration"); },
    configuration: () => push(<Configuration />, "Configuration"),
    back: () => {
      if (stack.length > 1) pop();
      else if (company) confirm("Quit Techomato Accounts?").then((ok) => { if (ok) getCurrentWindow().close(); });
    },
  });
  for (const [action, name] of VOUCHER_KEYS) globals[SHORTCUTS[action]] = () => openVoucher(name);
  globals[SHORTCUTS.otherVouchers] = () => { if (company && session?.permissions.includes("VoucherCreate")) push(<VoucherTypeList mode="entry" />, "Other Vouchers"); };
  globals["Alt+K"] = () => push(<CompanyMenu />, "Company");
  globals["Alt+Y"] = () => { if (company) push(<DataMenu />, "Data"); };
  globals["Alt+O"] = () => { if (company) push(<ImportMenu />, "Import"); };
  useKeys(globals);

  const top = stack[stack.length - 1];
  // Like Tally, the Gateway's panel shows only Date and Company; every key still works everywhere.
  const kind = kindOf(top?.title);
  return (
    <Ctx.Provider value={ctx}>
      <div className="shell">
        <header className="topbar">
          <span className="brand"><span className="brand-name">Techomato</span><span className="brand-sub">Accounts</span></span>
          <nav className="topmenu" aria-label="Application menu">
            <button className="tm" onClick={() => push(<CompanyMenu />, "Company")}><u>K</u>: Company</button>
            <button className="tm" disabled={!company} onClick={() => push(<DataMenu />, "Data")}><u>Y</u>: Data</button>
            <span className="tm off" title="Not available"><u>Z</u>: Exchange</span>
            <span className="tm off" title="Not available"><u>G</u>: Go To</span>
            <button className="tm" disabled={!company} onClick={() => push(<ImportMenu />, "Import")}><u>O</u>: Import</button>
            <span className="tm hint" title="Press Alt+E on a report"><u>E</u>: Export</span>
            <span className="tm off" title="Not available"><u>M</u>: Share</span>
            <span className="tm hint" title="Press Ctrl+P"><u>P</u>: Print</span>
            <button className="tm" onClick={() => push(<Help />, "Help")}><b>F1</b>: Help</button>
          </nav>
          {session?.user && <span className="top-meta">{session.user.username} ({session.user.role})</span>}
        </header>
        <div className="body">
          <main className="main">
            <div className="titlebar">
              <div className="crumbs">
                {stack.map((e, i) => <span key={e.id} className={i === stack.length - 1 ? "crumb cur" : "crumb"}>{e.title}</span>)}
              </div>
              <div className="tb-company">{company?.name ?? ""}</div>
              <button className="tb-close" aria-label="Close screen (Esc)" tabIndex={-1} onClick={() => globals[SHORTCUTS.back]?.(new KeyboardEvent("keydown"))}>×</button>
            </div>
            {stack.map((e) => <ScreenHost key={e.id} visible={e === top} active={e === top && !modal}>{e.el}</ScreenHost>)}
          </main>
          <RightPanel kind={kind} date={changeDate} period={changePeriod} company={() => push(<Startup />, "Select Company")} />
        </div>
        <BottomBar title={top?.title} kind={kind} voucherSaved={top?.title === "Voucher Alteration"} />
        <footer className={`status ${msg?.kind ?? ""}`} role="status">
          {msg?.text ?? "Enter: select/accept · Esc: back · Ctrl+A: save · Alt+C: create master · F1: help"}
        </footer>
        {modal}
      </div>
    </Ctx.Provider>
  );
}

