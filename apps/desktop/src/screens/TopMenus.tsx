// The menus behind Tally's top bar (K: Company, Y: Data, O: Import), as popups of the same grouping.
import { api } from "../api";
import { useApp } from "../context";
import { SubMenu } from "../components/SubMenu";
import { CompanyForm } from "./CompanyForm";
import { Configuration } from "./Configuration";
import { DataManagement } from "./DataManagement";
import { SecurityMenu } from "./Users";
import { Startup } from "./Startup";
import { TallyImport } from "./TallyImport";

export function CompanyMenu() {
  const app = useApp();
  const open = !!app.company;
  return (
    <SubMenu title="Company" items={[
      { label: "Create", hotkey: "C", onSelect: () => app.push(<CompanyForm mode="create" />, "Company Creation") },
      { label: "Alter", hotkey: "A", disabled: !open || !app.can("ManageCompany"), onSelect: () => app.push(<CompanyForm mode="alter" />, "Company Alteration") },
      { label: "Change (F3)", hotkey: "G", onSelect: () => app.push(<Startup />, "Select Company") },
      { label: "Shut", hotkey: "U", disabled: !open, onSelect: async () => {
        if (!(await app.confirm(`Close ${app.company?.name}?`))) return;
        await api.closeCompany();
        app.setCompany(null);
        app.reset(<Startup />, "Select Company");
      } },
      { label: "Configure", heading: true },
      { label: "Features (F11)", hotkey: "F", disabled: !open || !app.can("ManageCompany"), onSelect: () => app.push(<CompanyForm mode="alter" />, "Company Alteration") },
      { label: "Security", hotkey: "E", disabled: !open, onSelect: () => app.push(<SecurityMenu />, "Users & Security") },
      { label: "", gap: true },
      { label: "Quit", hotkey: "Q", onSelect: () => app.pop() },
    ]} />
  );
}

export function DataMenu() {
  const app = useApp();
  return (
    <SubMenu title="Data" items={[
      { label: "Company Data", heading: true },
      { label: "Backup & Restore", hotkey: "B", disabled: !app.can("Backup"), onSelect: () => app.push(<DataManagement />, "Data Management") },
      { label: "Configure", heading: true },
      { label: "Configuration", hotkey: "C", onSelect: () => app.push(<Configuration />, "Configuration") },
      { label: "", gap: true },
      { label: "Quit", hotkey: "Q", onSelect: () => app.pop() },
    ]} />
  );
}

export function ImportMenu() {
  const app = useApp();
  const d = !app.can("Import");
  return (
    <SubMenu title="Import" items={[
      { label: "Company Data", heading: true },
      { label: "Masters and Transactions (from Tally)", hotkey: "M", disabled: d, onSelect: () => app.push(<TallyImport />, "Tally Migration") },
      { label: "Configure", heading: true },
      { label: "Configuration", hotkey: "C", onSelect: () => app.push(<Configuration />, "Configuration") },
      { label: "", gap: true },
      { label: "Quit", hotkey: "Q", onSelect: () => app.pop() },
    ]} />
  );
}
