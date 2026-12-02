import { useEffect, useState } from "react";
import { api } from "../api";
import { SHORTCUTS } from "../keyboard";

export function Configuration() {
  const [info, setInfo] = useState<{ version: string; data_dir: string; companies_dir: string } | null>(null);
  useEffect(() => { api.appInfo().then(setInfo); }, []);
  return (
    <div className="report">
      <h2 className="report-title">Configuration</h2>
      <table className="grid compact"><tbody>
        <tr><td>Version</td><td>{info?.version}</td></tr>
        <tr><td>Application data</td><td>{info?.data_dir}</td></tr>
        <tr><td>Company data</td><td>{info?.companies_dir}</td></tr>
        <tr><td>Shortcut table</td><td>{Object.keys(SHORTCUTS).length} bindings (keyboard.ts → SHORTCUTS)</td></tr>
      </tbody></table>
      <p className="muted small">User-editable shortcut bindings and a custom company data location are planned (see ROADMAP.md). Esc to go back.</p>
    </div>
  );
}
