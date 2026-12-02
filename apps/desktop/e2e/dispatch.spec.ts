import { test, expect, createCompany, createLedger, goGateway } from "./fixtures";

test("dispatch details are saved with a sales invoice and come back on alteration", async ({ ui }) => {
  await createCompany(ui);
  await createLedger(ui, "Acme Ltd", "Sundry Debtors", { "GSTIN/UIN": "27AAPFU0939F1ZV" });
  await createLedger(ui, "Sales Account", "Sales Accounts");
  await ui.key("F8");
  const v = ui.page.locator(".voucher:visible");
  const pick = async (input: import("@playwright/test").Locator, name: string) => {
    await input.click(); await input.fill(name); await ui.page.waitForTimeout(150); await ui.key("Enter");
  };
  await pick(v.locator("input").nth(3), "Acme");
  await pick(v.locator("tbody tr").first().locator("input").first(), "Sales Account");
  await v.locator("input.num").first().fill("1000");
  await v.locator("input.rate").first().fill("18");
  await v.locator(".v-dispatch label", { hasText: "Motor Vehicle No." }).locator("input").fill("MH12AB1234");
  await ui.accept();
  await expect(ui.page.locator(".status")).toContainText("Sales voucher saved");
  await goGateway(ui);
  await ui.key("k");
  await ui.page.locator("section.screen:visible tbody tr", { hasText: "Acme" }).click();
  await ui.key("Enter");
  await expect(ui.page.locator(".v-dispatch:visible label", { hasText: "Motor Vehicle No." }).locator("input")).toHaveValue("MH12AB1234");
  await ui.key("Alt+p");
  await expect(ui.page.locator(".invoice")).toContainText("Vehicle no.: MH12AB1234");
});
