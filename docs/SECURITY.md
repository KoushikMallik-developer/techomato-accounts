# Security

* All SQL uses bound parameters (sqlx); no string-built SQL from user input.
* Tauri capabilities limited to core + open/save dialogs; strict CSP; no remote content.
* Company data is local; nothing is sent over the network.
* Migration reads source files only; never writes to Tally folders.
* Audit log records creates, alterations (with prior state), cancellations, deletes, backups, imports.

## Users and permissions (per company)

* Security is **off** until an Owner is created (Gateway → Users & Security). From then on the
  company requires login; the first user is logged in immediately.
* Passwords: Argon2id (default parameters), random salt, minimum 8 characters, never stored or
  logged in plain text. Failed logins give one message for unknown user / wrong password /
  disabled user. Every attempt is recorded in `login_history`.
* Roles: **Owner** (all), **Accountant** (all except users, company alteration, restore),
  **DataEntry** (create masters and vouchers, Day Book), **Viewer** (reports). At least one
  active Owner must always remain.
* Enforcement is in `techomato-store` itself (`Company::require`): every public method checks the
  permission, and the connection pool is crate-private, so a shell or plugin cannot bypass it.
  The UI only greys out what the store would refuse anyway.
* Audit log entries carry the acting username.

**Limits** (be explicit with users): the company file is not encrypted, so someone with file
access and SQLite tools can read the data or remove users; login protects the application, not
the file. Voucher-type-level and per-ledger permissions, approval workflows, session timeout and
password reset by email are not implemented. An Owner who forgets the password cannot recover it.
