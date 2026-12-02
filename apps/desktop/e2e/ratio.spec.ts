import { test, expect, createCompany, createLedger, goGateway, postVoucher } from "./fixtures";

test("ratio analysis: current ratio is current assets over current liabilities", async ({ ui }) => {
  await createCompany(ui);
  await createLedger(ui, "Owner Capital", "Capital Account");
  await createLedger(ui, "Gupta Supplies", "Sundry Creditors");
  await postVoucher(ui, "F7", [["Cash", "10000", ""], ["Owner Capital", "", "6000"], ["Gupta Supplies", "", "4000"]]);
  await goGateway(ui);
  await ui.key("r");
  const s = ui.page.locator("section.screen:visible");
  await expect(s).toContainText("Principal Ratios");
  await expect(s).toContainText("2.50 : 1");
  await ui.shot("ratio analysis");
  await goGateway(ui);
  await ui.key("o");
  await expect(s).toContainText("Trading Details");
  await expect(s).toContainText("Current Liabilities");
  await expect(s).toContainText("Sales Trend");
  await expect(s.locator(".bar-col")).not.toHaveCount(0);
});
