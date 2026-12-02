// Users & security: enable security (first Owner), manage users, change own password.
import { useEffect, useState } from "react";
import { api, errText, Role, User } from "../api";
import { useApp, useActive } from "../context";
import { Menu, MenuItem } from "../components/Menu";
import { Table } from "../components/Table";
import { Field, useFormKeys } from "../components/Form";

const ROLES: [Role, string][] = [
  ["Owner", "Everything, including users and restore"],
  ["Accountant", "Masters, vouchers incl. alteration, reports, backup, import"],
  ["DataEntry", "New vouchers and masters; Day Book only"],
  ["Viewer", "Reports only"],
];

export function SecurityMenu() {
  const app = useApp();
  const security = !!app.session?.security;
  const items: MenuItem[] = security
    ? [
        { label: "Users", hotkey: "U", disabled: !app.can("ManageUsers"), onSelect: () => app.push(<UserList />, "Users") },
        { label: "Create user", hotkey: "C", disabled: !app.can("ManageUsers"), onSelect: () => app.push(<UserForm />, "User Creation") },
        { label: "Change my password", hotkey: "P", onSelect: () => app.push(<ChangePassword />, "Change Password") },
        { label: "Login history", hotkey: "H", disabled: !app.can("ManageUsers"), onSelect: () => app.push(<LoginHistory />, "Login History") },
      ]
    : [{ label: "Enable security (create Owner)", hotkey: "E", onSelect: () => app.push(<UserForm first />, "Enable Security") }];
  return (
    <div className="split">
      <div className="panel info">
        <h2>Users & Security</h2>
        {security ? (
          <p>Security is <b>on</b> for this company. Logged in as <b>{app.session?.user?.username}</b> ({app.session?.user?.role}).</p>
        ) : (
          <p>Security is <b>off</b>: anyone who can open this company file can do everything. Create an Owner to require login.</p>
        )}
        <h3>Roles</h3>
        {ROLES.map(([r, d]) => <div key={r} className="kv"><span>{r}</span><span className="muted small">{d}</span></div>)}
        <p className="muted small">Permissions are enforced by the accounting engine, not just this screen. Passwords are stored as Argon2 hashes.</p>
      </div>
      <Menu title="Security" items={items} />
    </div>
  );
}

function UserList() {
  const app = useApp();
  const active = useActive();
  const [users, setUsers] = useState<User[]>([]);
  useEffect(() => { if (active) api.users().then(setUsers).catch((e) => app.notify(errText(e), "error")); }, [active]);
  return (
    <div className="report">
      <h2 className="report-title">Users</h2>
      <Table rows={users} cols={[
        { head: "User name", cell: (u) => u.username },
        { head: "Role", cell: (u) => u.role, width: "160px" },
        { head: "Status", cell: (u) => (u.active ? "Active" : "Disabled"), width: "120px" },
      ]} onEnter={(u) => app.push(<UserForm user={u} />, "User Alteration")} />
      <p className="muted small">Enter to alter · Esc back</p>
    </div>
  );
}

function UserForm({ user, first }: { user?: User; first?: boolean }) {
  const app = useApp();
  const [username, setUsername] = useState(user?.username ?? "");
  const [role, setRole] = useState<Role>(user?.role ?? (first ? "Owner" : "DataEntry"));
  const [password, setPassword] = useState("");
  const [confirm, setConfirm] = useState("");
  const [active, setActive] = useState(user?.active ?? true);
  const save = async () => {
    if (password !== confirm) return app.notify("Passwords do not match", "error");
    if (!user && !password) return app.notify("Set a password", "error");
    try {
      const session = await api.saveUser({ id: user?.id ?? null, username, role, password, active });
      app.setSession(session);
      app.notify(first ? "Security enabled. You are logged in as the Owner." : `User ${username} saved`);
      app.pop();
    } catch (e) { app.notify(errText(e), "error"); }
  };
  useFormKeys(save);
  return (
    <div className="form narrow" data-form>
      <h2 className="form-title">{first ? "Enable security: create the Owner" : user ? "User Alteration" : "User Creation"}</h2>
      <Field label="User name"><input autoFocus value={username} onChange={(e) => setUsername(e.target.value)} /></Field>
      <Field label="Role">
        <select value={role} disabled={first} onChange={(e) => setRole(e.target.value as Role)}>
          {ROLES.map(([r]) => <option key={r} value={r}>{r}</option>)}
        </select>
      </Field>
      <Field label={user ? "New password" : "Password"} hint={user ? "Leave blank to keep the current password" : "At least 8 characters"}>
        <input type="password" autoComplete="new-password" value={password} onChange={(e) => setPassword(e.target.value)} />
      </Field>
      <Field label="Repeat password"><input type="password" autoComplete="new-password" value={confirm} onChange={(e) => setConfirm(e.target.value)} /></Field>
      {user && (
        <Field label="Status">
          <select value={active ? "Active" : "Disabled"} onChange={(e) => setActive(e.target.value === "Active")}><option>Active</option><option>Disabled</option></select>
        </Field>
      )}
      {first && <p className="warn small">From now on this company requires login. Keep the Owner password safe: it cannot be recovered.</p>}
      <p className="muted small">Ctrl+A accept · Esc quit</p>
    </div>
  );
}

function ChangePassword() {
  const app = useApp();
  const [old, setOld] = useState("");
  const [pw, setPw] = useState("");
  const [again, setAgain] = useState("");
  const save = async () => {
    if (pw !== again) return app.notify("Passwords do not match", "error");
    try { await api.changePassword(old, pw); app.notify("Password changed"); app.pop(); } catch (e) { app.notify(errText(e), "error"); }
  };
  useFormKeys(save);
  return (
    <div className="form narrow" data-form>
      <h2 className="form-title">Change password</h2>
      <Field label="Current password"><input autoFocus type="password" autoComplete="current-password" value={old} onChange={(e) => setOld(e.target.value)} /></Field>
      <Field label="New password"><input type="password" autoComplete="new-password" value={pw} onChange={(e) => setPw(e.target.value)} /></Field>
      <Field label="Repeat new password"><input type="password" autoComplete="new-password" value={again} onChange={(e) => setAgain(e.target.value)} /></Field>
    </div>
  );
}

function LoginHistory() {
  const app = useApp();
  const [rows, setRows] = useState<[string, string, boolean][]>([]);
  useEffect(() => { api.loginHistory().then(setRows).catch((e) => app.notify(errText(e), "error")); }, []);
  return (
    <div className="report">
      <h2 className="report-title">Login history <span className="muted">latest 200</span></h2>
      <Table rows={rows} rowClass={(r) => (r[2] ? "" : "overdue")} cols={[
        { head: "When (UTC)", cell: (r) => r[0], width: "180px" },
        { head: "User name", cell: (r) => r[1] },
        { head: "Result", cell: (r) => (r[2] ? "Success" : "Failed"), width: "120px" },
      ]} />
    </div>
  );
}
