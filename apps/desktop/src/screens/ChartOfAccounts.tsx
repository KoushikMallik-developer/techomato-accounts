// Chart of accounts: group hierarchy with ledgers; Enter alters the selected master.
import { useMemo } from "react";
import { useApp } from "../context";
import { Table } from "../components/Table";
import { drcr } from "../format";
import { GroupForm, LedgerForm } from "./Masters";

interface Node { kind: "group" | "ledger"; id: number; name: string; depth: number; info: string }

export function ChartOfAccounts() {
  const app = useApp();
  const rows = useMemo(() => {
    const out: Node[] = [];
    const walk = (parent: number | null, depth: number) => {
      for (const g of app.groups.filter((x) => x.parent_id === parent)) {
        out.push({ kind: "group", id: g.id, name: g.name, depth, info: parent === null ? g.nature : "" });
        walk(g.id, depth + 1);
        for (const l of app.ledgers.filter((x) => x.group_id === g.id)) {
          out.push({ kind: "ledger", id: l.id, name: l.name, depth: depth + 1, info: drcr(l.opening) });
        }
      }
    };
    walk(null, 0);
    return out;
  }, [app.groups, app.ledgers]);

  return (
    <div className="report">
      <h2 className="report-title">Chart of Accounts <span className="muted">{app.groups.length} groups · {app.ledgers.length} ledgers</span></h2>
      <Table
        rows={rows}
        rowClass={(r) => r.kind}
        cols={[
          { head: "Particulars", cell: (r) => <span style={{ paddingLeft: r.depth * 18 }}>{r.name}</span> },
          { head: "Nature / Opening", cell: (r) => r.info, num: true, width: "200px" },
        ]}
        onEnter={(r) => app.push(r.kind === "group" ? <GroupForm id={r.id} /> : <LedgerForm id={r.id} />, r.kind === "group" ? "Group Alteration" : "Ledger Alteration")}
      />
    </div>
  );
}
