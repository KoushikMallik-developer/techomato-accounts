import { test, expect, createCompany, createLedger, goGateway, postVoucher } from "./fixtures";

test("cash flow: inflow and outflow of cash for the month", async ({ ui }) => {
  await createCompany(ui);
  await createLedger(ui, "Rent Expense", "Indirect Expenses");
  await createLedger(ui, "Owner Capital", "Capital Account");
  await postVoucher(ui, "F6", [["Cash", "5000", ""], ["Owner Capital", "", "5000"]]);
  await goGateway(ui);
  await postVoucher(ui, "F5", [["Rent Expense", "1200", ""], ["Cash", "", "1200"]]);
  await goGateway(ui);
  await ui.key("d");
  await ui.key("c");
  const total = ui.page.locator("section.screen:visible tfoot tr");
  await expect(total).toContainText("5,000.00");
  await expect(total).toContainText("1,200.00");
  await expect(total).toContainText("3,800.00");
});
