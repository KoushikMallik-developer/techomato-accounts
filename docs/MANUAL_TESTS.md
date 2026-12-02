# Manual test checklist

The Playwright suite (`npm run e2e` in `apps/desktop`) drives the real app, but it cannot press a physical
printer's button or click through Windows' own file windows. Run this list on a real machine before a release,
and write the date, Windows version and result at the bottom.

## Printing (needs a printer, or "Microsoft Print to PDF")
- [ ] Sales invoice: Alt+P, Ctrl+P, choose a printer. Pages fit; logo, GST table and amount in words are visible.
- [ ] Alt+T cycles A4 / A5 / Thermal; the printed page size follows it.
- [ ] Receipt/payment voucher: Alt+P then Ctrl+P prints one A5 landscape page.
- [ ] Payslips: Alt+P then Ctrl+P prints one payslip per page.
- [ ] Cheque: print on plain paper first, hold it over a real cheque leaf against a light, and note any offset
  (the layout is generic; banks differ).
- [ ] Cancelled voucher prints with the CANCELLED mark.

## Save as PDF (Alt+S on invoice, voucher and payslip print screens)
- [ ] The Save window opens, a file name is suggested, and the saved PDF opens in a viewer.
- [ ] The PDF contains only the document (no menus, no hint line) and matches the screen.
- [ ] Cancelling the Save window leaves no file and no error.

## File windows
- [ ] Backup now: file appears in the backups folder; Data Management lists it.
- [ ] Restore: choose a backup file; a wrong/corrupt file is refused and the open company is untouched.
- [ ] Import from Tally: choose an XML file; the preview appears before anything is written.
- [ ] Invoice Print Settings: choose a PNG logo; a non-image or very large file is refused.
- [ ] GSTR-1 JSON export: Save window, file written.
- [ ] Bank statement CSV import: choose a file; nothing is posted until confirmed.

## Install / upgrade
- [ ] Fresh install of the NSIS installer on Windows 10/11 x64; the app starts and creates a company.
- [ ] Install over an older version; existing companies open and migrate; check a pre-upgrade backup exists and the data is intact.
- [ ] Uninstall leaves company files alone.

## Result log
| Date | Windows version | Tester | Passed | Notes |
|------|-----------------|--------|--------|-------|
|      |                 |        |        |       |
