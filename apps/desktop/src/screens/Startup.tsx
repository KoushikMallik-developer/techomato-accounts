// Company selection and first-run screen (create a company or migrate from Tally).
import { useEffect, useState } from "react";
import { api, errText, CompanySummary } from "../api";
import { useApp, useActive } from "../context";
import { Menu, MenuItem } from "../components/Menu";
import { CompanyForm } from "./CompanyForm";
import { TallyImport } from "./TallyImport";
import { useKeys } from "../keyboard";

export function Startup() {
  const app = useApp();
  const active = useActive();
  const [list, setList] = useState<CompanySummary[] | null>(null);
  const [problems, setProblems] = useState<string[]>([]);
  const [dir, setDir] = useState("");

  const load = () =>
    api.listCompanies().then((r) => { setList(r.companies); setProblems(r.unreadable); }).catch((e) => app.notify(errText(e), "error"));
  useEffect(() => { if (active) load(); api.appInfo().then((i) => setDir(i.companies_dir)); }, [active]);
  useKeys({ Escape: () => { if (!app.company) return true; return false; } }, active); // nothing behind the first screen

  const open = async (c: CompanySummary) => {
    try {
      const r = await api.openCompany(c.path);
      await app.enterCompany(r.info, r.needs_login);
    } catch (e) {
      app.notify(errText(e), "error");
    }
  };

  if (list === null) return <div className="pad muted">Loading companies…</div>;

  const firstRun = list.length === 0;
  const items: MenuItem[] = [
    ...(list.length ? [{ label: "List of Companies", heading: true } as MenuItem] : []),
    ...list.map((c) => ({ label: `${c.name}   (FY from ${c.fy_start})`, onSelect: () => open(c) })),
    { label: firstRun ? "Get started" : "Other options", heading: true },
    { label: "Create Company", hotkey: "C", onSelect: () => app.push(<CompanyForm mode="create" />, "Company Creation") },
    { label: "Migrate from Tally", hotkey: "M", onSelect: () => app.push(<TallyImport />, "Tally Migration") },
  ];

  return (
    <div className="split">
      <div className="panel info">
        <h2>{firstRun ? "Welcome to Techomato Accounts" : "Select Company"}</h2>
        {firstRun ? (
          <>
            <p>No companies yet. You can create a new company, or bring your books across from Tally.</p>
            <p><b>Migrate from Tally</b> can detect Tally installations, browse an installation or data folder, or read exported XML files. Your Tally data is only ever read, never changed.</p>
            <p>You can always migrate later from Gateway → Import from Tally.</p>
          </>
        ) : (
          <p>Use ↑ ↓ and Enter to open a company.</p>
        )}
        <p className="muted small">Company data folder:<br />{dir}</p>
        {problems.length > 0 && (
          <div className="warn small">
            <b>Some files could not be read:</b>
            {problems.map((p) => <div key={p}>{p}</div>)}
          </div>
        )}
      </div>
      <Menu title="Company" items={items} />
    </div>
  );
}
