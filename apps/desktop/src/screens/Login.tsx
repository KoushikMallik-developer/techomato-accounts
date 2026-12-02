// Company login (shown when the company has users).
import { useState } from "react";
import { api, errText } from "../api";
import { useApp } from "../context";
import { Field, useFormKeys } from "../components/Form";
import { Gateway } from "./Gateway";
import { Startup } from "./Startup";
import { useKeys } from "../keyboard";
import { useActive } from "../context";

export function Login() {
  const app = useApp();
  const active = useActive();
  const [username, setUsername] = useState("");
  const [password, setPassword] = useState("");
  const [busy, setBusy] = useState(false);

  const submit = async () => {
    if (busy) return;
    setBusy(true);
    try {
      app.setSession(await api.login(username, password));
      await app.reload();
      app.reset(<Gateway />, "Gateway of Techomato");
    } catch (e) {
      setPassword("");
      app.notify(errText(e), "error");
    } finally {
      setBusy(false);
    }
  };
  // Enter on the password field logs in directly (no Accept? prompt for a login).
  useFormKeys(submit, {
    Enter: (e) => {
      const t = e.target as HTMLInputElement;
      if (t.type === "password") submit();
      else t.closest("[data-form]")?.querySelector<HTMLInputElement>("input[type=password]")?.focus();
    },
  });
  useKeys({
    Escape: () => {
      api.closeCompany().then(() => { app.setCompany(null); app.reset(<Startup />, "Select Company"); });
    },
  }, active);

  return (
    <div className="form narrow" data-form>
      <h2 className="form-title">Log in to {app.company?.name}</h2>
      <Field label="User name"><input autoFocus value={username} onChange={(e) => setUsername(e.target.value)} autoComplete="username" /></Field>
      <Field label="Password"><input type="password" value={password} onChange={(e) => setPassword(e.target.value)} autoComplete="current-password" /></Field>
      <p className="muted small">Enter to log in · Esc to choose another company</p>
    </div>
  );
}
