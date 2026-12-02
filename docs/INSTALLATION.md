# Installation

Modern x64: run `Techomato Accounts_<version>_x64-setup.exe` (per-user install, no admin).
The installer downloads WebView2 if missing.

* Program files: per-user install directory chosen by the installer.
* Company data: `%APPDATA%\com.techomato.accounts\Companies\*.tacc`
* Backups: `%APPDATA%\com.techomato.accounts\Backups\`

Uninstalling removes the program only; company data and backups stay. Upgrades apply schema
migrations on company open. Planned: automatic backup before a schema upgrade, custom data
location, and legacy/ARM64 installers (see WINDOWS_COMPATIBILITY.md).
