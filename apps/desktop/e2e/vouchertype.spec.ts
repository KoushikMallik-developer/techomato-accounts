import { test, expect, createCompany, createLedger, goGateway } from "./fixtures";

test("voucher type: create a numbered Payment type and enter a voucher from F10", async ({ ui }) => {
  await createCompany(ui);
  await ui.key("c"); await ui.key("v");
  const f = (label: string) => ui.page.locator("label.field:visible", { hasText: label }).locator("input").first();
  await f("Name").fill("Cash Payment");
  const base = f("Select type of voucher");
  await base.click(); await base.fill("Payment"); await ui.page.waitForTimeout(150); await ui.key("Enter");
  await f("Number prefix").fill("CP-");
  await f("Next voucher number").fill("100");
  await ui.accept();
  await expect(ui.page.locator(".status")).toContainText("Cash Payment saved");
  await goGateway(ui);
  await ui.key("F10");
  const pick = ui.page.locator("label.field:visible", { hasText: "Type of voucher" }).locator("input");
  await pick.click(); await pick.fill("Cash Payment"); await ui.page.waitForTimeout(150); await ui.key("Enter");
  await expect(ui.page.locator(".voucher:visible .v-type")).toContainText("Cash Payment");
  await expect(ui.page.locator(".voucher:visible .v-no input")).toHaveAttribute("placeholder", /CP-100/);
});
