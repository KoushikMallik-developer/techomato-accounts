// A Gateway sub-menu: a small centred menu box, like Tally's, with the parent menu named above it.
import { Menu, MenuItem } from "./Menu";

export function SubMenu({ title, items }: { title: string; items: MenuItem[] }) {
  return (
    <div className="submenu">
      <div className="menu-wrap">
        <div className="sub-parent">Gateway of Techomato</div>
        <Menu title={title} items={items} />
      </div>
    </div>
  );
}
