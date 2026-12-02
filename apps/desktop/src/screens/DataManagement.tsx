// Backup and restore. Restore previews the backup, asks for confirmation, and keeps
// the current company file aside so nothing is lost if the restore was a mistake.
import { useEffect, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { api, errText } from "../api";
import { useApp, useActive } from "../context";
import { Menu } from "../components/Menu";

export function DataManagement() {
  const app = useApp();
  const active = useActive();
  const [history, setHistory] = useState<[string, string, boolean][]>([]);
  const [dir, setDir] = useState("");
  const load = () => api.backupHistory().then(setHistory).catch((e) => app.notify(errText(e), "error"));
  useEffect(() => { if (active) { load(); api.backupsDir().then(setDir); } }, [active]);

  const backup = async () => {
    try { const s = await api.backup(); app.notify(`Backup verified: ${s.path}`); load(); } catch (e) { app.notify(errText(e), "error"); }
  };
  const restore = async () => {
    const path = await open({ defaultPath: dir, filters: [{ name: "Techomato backup", extensions: ["bak", "tacc"] }] });
    if (!path || Array.isArray(path)) return;
    try {
      const s = await api.inspectBackup(path);
      if (!(await app.confirm(`Restore "${s.name}" (FY from ${s.fy_start}) over the open company ${app.company?.name}? The current data is kept as a .pre-restore copy.`))) return;
      const r = await api.restoreBackup(path);
      app.notify(`Restored. Previous data kept at ${r.kept ?? "(none)"}`);
      // The restored file may have different users: start a fresh session.
      await app.enterCompany(await api.companyInfo(), r.needs_login);
    } catch (e) { app.notify(errText(e), "error"); }
  };

  return (
    <div className="split">
      <div className="panel info">
        <h2>Data Management</h2>
        <p>Backups are full, verified snapshots of the company, taken while you work.</p>
        <p className="muted small">Backup folder: {dir}</p>
        <h3>Backup history</h3>
        <div className="small">
          {history.length === 0 && <div className="muted">No backups yet.</div>}
          {history.slice(0, 15).map(([at, p, ok]) => <div key={p}>{at} · {ok ? "verified" : "FAILED verification"} · <span className="muted">{p}</span></div>)}
        </div>
      </div>
      <Menu title="Data" items={[
        { label: "Backup now", hotkey: "B", onSelect: backup },
        { label: "Restore from backup", hotkey: "R", onSelect: restore },
      ]} />
    </div>
  );
}
