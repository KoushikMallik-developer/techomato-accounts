import { test, expect, createCompany, createLedger, goGateway, postVoucher } from "./fixtures";

test("day book: A adds a voucher, and the bottom bar button does the same", async ({ ui }) => {
  await createCompany(ui);
  await ui.key("k");
  await ui.key("a");
  await expect(ui.page.locator(".voucher:visible")).toBeVisible();
  await ui.key("Escape");
  await goGateway(ui);
  await ui.key("k");
  await ui.page.locator(".kbottom .kb", { hasText: "Add Vch" }).click();
  await expect(ui.page.locator(".voucher:visible")).toBeVisible();
});

test("day book: 2 duplicates a voucher into a new one, D cancels the selected one", async ({ ui }) => {
  await createCompany(ui);
  await createLedger(ui, "Rent Expense", "Indirect Expenses");
  await postVoucher(ui, "F5", [["Rent Expense", "700", ""], ["Cash", "", "700"]]);
  await goGateway(ui);
  await ui.key("k");
  const row = ui.page.locator("section.screen:visible tbody tr", { hasText: "Rent Expense" });
  await row.click();
  await ui.key("2");
  await expect(ui.page.locator(".voucher:visible")).toBeVisible();
  await ui.accept();
  await expect(ui.page.locator(".status")).toContainText("saved");
  await ui.key("Escape");
  await expect(ui.page.locator("section.screen:visible tbody tr", { hasText: "Rent Expense" })).toHaveCount(2);
  await ui.page.locator("section.screen:visible tbody tr", { hasText: "Rent Expense" }).first().click();
  await ui.key("d");
  await ui.page.locator("input:visible").last().fill("duplicate by mistake");
  await ui.key("Enter");
  await expect(ui.page.locator("section.screen:visible tbody tr.cancelled")).toHaveCount(1);
});

test("day book: I inserts a voucher dated like the selected one", async ({ ui }) => {
  await createCompany(ui);
  await createLedger(ui, "Rent Expense", "Indirect Expenses");
  await postVoucher(ui, "F5", [["Rent Expense", "300", ""], ["Cash", "", "300"]]);
  await goGateway(ui);
  await ui.key("k");
  const row = ui.page.locator("section.screen:visible tbody tr", { hasText: "Rent Expense" });
  const date = (await row.locator("td").first().innerText()).trim();
  await row.click();
  await ui.key("i");
  await expect(ui.page.locator(".voucher:visible .v-date input")).toHaveValue(date);
});
