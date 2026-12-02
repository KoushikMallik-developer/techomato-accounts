import { useEffect, useState } from "react";
import { api, errText, AuditEntry } from "../api";
import { useApp, useActive } from "../context";
import { Table } from "../components/Table";
import { useReportKeys, ReportHint } from "../components/ReportKeys";

export function AuditLog() {
  const app = useApp();
  const active = useActive();
  const [rows, setRows] = useState<AuditEntry[]>([]);
  useEffect(() => { if (active) api.auditLog().then(setRows).catch((e) => app.notify(errText(e), "error")); }, [active]);
  useReportKeys("Audit Log", () => [["When (UTC)", "User", "Action", "Entity", "Id", "Detail"], ...rows.map((r) => [r.at, r.username, r.action, r.entity, r.entity_id ?? "", r.detail])]);
  return (
    <div className="report">
      <h2 className="report-title">Audit Log <span className="muted">latest 500 changes</span></h2>
      <Table rows={rows} cols={[
        { head: "When (UTC)", cell: (r) => r.at, width: "160px" },
        { head: "User", cell: (r) => r.username, width: "100px" },
        { head: "Action", cell: (r) => r.action, width: "80px" },
        { head: "Entity", cell: (r) => r.entity, width: "80px" },
        { head: "Id", cell: (r) => r.entity_id ?? "", width: "60px" },
        { head: "Detail", cell: (r) => <span className="clip">{r.detail}</span> },
      ]} />
      <ReportHint />
    </div>
  );
}
