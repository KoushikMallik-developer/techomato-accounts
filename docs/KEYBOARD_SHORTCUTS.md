# Keyboard shortcuts

Defined once in `apps/desktop/src/keyboard.ts` (`SHORTCUTS`); press F1 in the app for the list.

| Key | Action | Key | Action |
|---|---|---|---|
| F1 | Help | F8 | Sales |
| F2 | Change current date | F9 | Purchase |
| Alt+F2 | Change period | Ctrl+F8 / Ctrl+F9 | Credit / Debit Note |
| F3 | Select company | Ctrl+F10 | Memorandum |
| F4 | Contra | F11 | Company alteration |
| F5 | Payment | F12 | Configuration |
| F6 | Receipt | Ctrl+A | Accept / save |
| F7 | Journal | Alt+C | Create master from a list |
| Esc | Back / quit | Alt+X | Cancel voucher |
| Alt+F7 | Stock Journal | Ctrl+H | Item ↔ accounting invoice |
| Alt+J | GSTR-1 JSON export | 1–7 | GSTR-1 sections |
| Alt+D | Delete master (if unused) | Ctrl+V | Invoice ↔ voucher mode |
| Alt+E | Export report CSV | Ctrl+P | Print / PDF |
| Enter | Select, next field, drill down | ↑↓ PgUp PgDn | Move |

Bill-wise Details: Enter on a party amount opens it; Enter on the last amount adds a row for the
remainder or accepts; Alt+D removes a row. Outstandings: Alt+F1 toggles bill-wise / party-wise.
Login: Enter on the password logs in; Esc returns to company selection.

Menus: the underlined letter selects (greyed items are not permitted for the logged-in role). Voucher entry: Enter on an empty ledger row jumps to
narration; Enter in narration asks to accept. Exact Tally parity of every binding has not been
verified against a particular Tally release; user-editable bindings are planned.
