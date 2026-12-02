import { test, expect, createCompany, createLedger, goGateway, fillVoucher } from "./fixtures";

test("bank allocation, optional and post-dated vouchers", async ({ ui }) => {
  await createCompany(ui);
  await createLedger(ui, "HDFC Bank", "Bank Accounts");
  await createLedger(ui, "Office Rent", "Indirect Expenses");
  await ui.key("F5");
  await fillVoucher(ui, [["Office Rent", "2500", ""], ["HDFC Bank", "", "2500"]]);
  const box = ui.page.locator(".v-bank:visible");
  await expect(box).toBeVisible();
  await box.locator("input").nth(1).fill("000777");   // Inst. No. (the first input is the Transaction Type picker)
  await box.locator("input").nth(2).fill("1-6-2026"); // Inst. Date
  await box.locator("input").nth(3).fill("HDFC");
  await ui.key("Control+t");
  await expect(ui.page.locator(".v-flags:visible")).toContainText("Post-dated");
  await ui.accept();
  await expect(ui.page.locator(".status")).toContainText("Payment voucher saved");
  await goGateway(ui);
  await ui.key("n"); // Banking
  await ui.key("p");
  await expect(ui.page.locator("section.screen:visible tbody tr", { hasText: "000777" })).toContainText("2,500.00");
});
