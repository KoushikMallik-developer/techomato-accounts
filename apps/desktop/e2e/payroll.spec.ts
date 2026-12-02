import { test, expect, createCompany, createLedger, goGateway } from "./fixtures";

test("payroll: add employees, run a month with unpaid days, read payslips, month cannot run twice", async ({ ui }) => {
  await createCompany(ui);
  await createLedger(ui, "Salaries", "Indirect Expenses");
  await createLedger(ui, "Salary Payable", "Current Liabilities");
  await createLedger(ui, "PF Payable", "Current Liabilities");
  await ui.key("d"); await ui.key("s"); await ui.key("y");
  const screen = ui.page.locator("section.screen:visible");
  await expect(screen).toContainText("No payroll run yet");

  await ui.key("Alt+e");
  for (const [name, gross, pct] of [["Asha", "30000", "12"], ["Ravi", "15000", "0"]]) {
    await ui.key("Alt+c");
    await ui.field("Name", name);
    await ui.field("Monthly gross pay", gross);
    await ui.field("Deduction %", pct);
    await ui.accept();
  }
  await expect(ui.page.locator("section.screen:visible")).toContainText("Ravi");
  await ui.shot("employees");
  await ui.key("Escape");

  const pick = async (label: string, name: string) => {
    const p = ui.page.locator("label.field:visible", { hasText: label }).locator("input").first();
    await p.click();
    await p.fill(name);
    await ui.page.waitForTimeout(150);
    await ui.key("Enter");
  };
  const run = async (month: string, unpaid: string) => {
    await ui.key("Alt+r");
    await ui.field("Month", month);
    await pick("Salary expense ledger", "Salaries");
    await pick("Salary payable ledger", "Salary Payable");
    await pick("Deductions payable ledger", "PF Payable");
    await ui.field("Unpaid days - Asha", unpaid);
    await ui.shot(`run ${month}`);
    await ui.accept();
  };
  await run("2026-11", "3"); // November: 30 days -> Asha earns 27,000, PF 3,240
  const row = screen.locator("tbody tr", { hasText: "2026-11" });
  await expect(row).toContainText("42,000.00");
  await expect(row).toContainText("3,240.00");
  await expect(row).toContainText("38,760.00");
  await ui.shot("payroll run");

  await test.step("payslips show each employee", async () => {
    await ui.key("Enter");
    const slips = ui.page.locator("section.screen:visible");
    await expect(slips.locator("tr", { hasText: "Asha" })).toContainText("23,760.00");
    await expect(slips.locator("tr", { hasText: "Ravi" })).toContainText("15,000.00");
    await ui.shot("payslips");
    await ui.key("Alt+p");
    const sheets = ui.page.locator(".payslip");
    await expect(sheets).toHaveCount(2);
    await expect(sheets.first()).toContainText("PAYSLIP - 2026-11");
    await expect(sheets.first()).toContainText("Asha");
    await expect(sheets.first()).toContainText("23,760.00");
    await expect(sheets.first()).toContainText("Twenty Three Thousand Seven Hundred Sixty");
    await ui.shot("payslip print");
    await ui.key("Escape");
    await ui.key("Escape");
  });

  await test.step("the same month cannot be run again", async () => {
    await run("2026-11", "0");
    await expect(ui.page.locator(".status")).toContainText("already been run");
  });
});
