import { test, expect, createCompany, createLedger, goGateway, postVoucher } from "./fixtures";

test("funds flow balances, and negative ledgers flags an overdrawn cash book", async ({ ui }) => {
  await createCompany(ui);
  await createLedger(ui, "Rent Expense", "Indirect Expenses");
  await createLedger(ui, "Owner Capital", "Capital Account");
  await postVoucher(ui, "F6", [["Cash", "5000", ""], ["Owner Capital", "", "5000"]]);
  await goGateway(ui);
  await postVoucher(ui, "F5", [["Rent Expense", "1200", ""], ["Cash", "", "1200"]]);
  await goGateway(ui);
  await ui.key("d"); await ui.key("f");
  const rows = ui.page.locator("section.screen:visible tbody tr");
  await expect(rows.filter({ hasText: "Net Loss" })).toContainText("1,200.00");
  await expect(rows.filter({ hasText: "Increase in Working Capital" })).toContainText("3,800.00");
  await expect(ui.page.locator("section.screen:visible tfoot tr")).toContainText("5,000.00");
  await expect(ui.page.locator("section.screen:visible .warn-inline")).toHaveCount(0);

  await ui.key("Escape");
  await goGateway(ui);
  await postVoucher(ui, "F5", [["Rent Expense", "9000", ""], ["Cash", "", "9000"]]); // cash goes to -5,200
  await goGateway(ui);
  await ui.key("d"); await ui.key("x"); await ui.key("l");
  await expect(ui.page.locator("section.screen:visible tbody tr", { hasText: "Cash" })).toContainText("5,200.00");
});
