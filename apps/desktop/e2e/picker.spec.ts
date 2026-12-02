import { test, expect, createCompany, createLedger } from "./fixtures";

test("Enter on an empty required dropdown takes the highlighted first item", async ({ ui }) => {
  await createCompany(ui);
  await createLedger(ui, "Aaa Expense", "Indirect Expenses");
  await ui.key("d"); await ui.key("s"); await ui.key("y"); // Payroll
  await ui.key("Alt+r");
  const field = ui.page.locator("label.field:visible", { hasText: "Salary expense ledger" }).locator("input").first();
  await field.click();
  const first = await ui.page.locator(".picker-opt.sel").first().innerText();
  await ui.shot("dropdown open, first item highlighted");
  await ui.key("Enter");
  await expect(field).toHaveValue(first.split("\n")[0].trim());
  await ui.shot("first item selected");
});

test("arrow down then Enter picks the second item", async ({ ui }) => {
  await createCompany(ui);
  await ui.key("d"); await ui.key("s"); await ui.key("y");
  await ui.key("Alt+r");
  const field = ui.page.locator("label.field:visible", { hasText: "Salary payable ledger" }).locator("input").first();
  await field.click();
  const second = await ui.page.locator(".picker-opt").nth(1).innerText();
  await ui.key("ArrowDown");
  await ui.key("Enter");
  await expect(field).toHaveValue(second.split("\n")[0].trim());
});
