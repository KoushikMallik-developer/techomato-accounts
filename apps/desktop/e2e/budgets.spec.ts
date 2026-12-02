import { test, expect, createCompany, createLedger, goGateway, postVoucher } from "./fixtures";

test("budgets: set a target, see actual and balance, then remove it", async ({ ui }) => {
  await createCompany(ui);
  await createLedger(ui, "Rent Expense", "Indirect Expenses");
  await createLedger(ui, "Owner Capital", "Capital Account");
  await postVoucher(ui, "F6", [["Cash", "5000", ""], ["Owner Capital", "", "5000"]]);
  await goGateway(ui);
  await postVoucher(ui, "F5", [["Rent Expense", "1200", ""], ["Cash", "", "1200"]]);
  await goGateway(ui);
  await ui.key("d"); await ui.key("s"); await ui.key("b");
  const screen = ui.page.locator("section.screen:visible");
  await expect(screen).toContainText("No budgets set");
  await ui.key("Alt+c");
  const picker = ui.page.locator("label.field:visible", { hasText: "Ledger" }).locator("input").first();
  await picker.click();
  await picker.fill("Rent");
  await ui.page.waitForTimeout(150);
  await ui.key("Enter");
  await ui.field("Annual budget", "4000");
  await ui.shot("budget form");
  await ui.accept();
  const row = screen.locator("tbody tr", { hasText: "Rent Expense" });
  await expect(row).toContainText("4,000.00");
  await expect(row).toContainText("1,200.00");
  await expect(row).toContainText("2,800.00");
  await expect(row).toContainText("30%");
  await ui.shot("budget vs actual");
  await test.step("0 removes the budget", async () => {
    await ui.key("Enter");
    await ui.field("Annual budget", "0");
    await ui.accept();
    await expect(screen).toContainText("No budgets set");
  });
});
