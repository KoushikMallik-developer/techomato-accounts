# Backup and restore

Gateway → Data Management.

* **Backup**: `VACUUM INTO` creates a consistent snapshot while the company is open; the copy is
  then opened read-only and checked (`PRAGMA integrity_check` + company record). History is kept.
  Existing backups are never overwritten.
* **Restore**: pick a file → preview (name, FY) → confirm. The backup is verified, copied to a
  temp file, verified again, the current company file is **kept** as
  `*.tacc.pre-restore-<timestamp>`, then swapped in. A failed restore leaves the live company
  untouched; a failed swap puts the original back.
* Every Tally import takes a `pre-import-*.tacc.bak` backup first.

Not yet: scheduled backups, encryption, compression, financial-year-only backups.
