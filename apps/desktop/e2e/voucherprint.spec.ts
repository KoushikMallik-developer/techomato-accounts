import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { test, expect, createCompany, createLedger, goGateway, postVoucher } from "./fixtures";

test("a payment voucher can be opened and printed with debit, credit and amount in words", async ({ ui }) => {
  await createCompany(ui);
  await createLedger(ui, "Rent Expense", "Indirect Expenses");
  await createLedger(ui, "Owner Capital", "Capital Account");
  await postVoucher(ui, "F6", [["Cash", "5000", ""], ["Owner Capital", "", "5000"]]);
  await goGateway(ui);
  await postVoucher(ui, "F5", [["Rent Expense", "1234.50", ""], ["Cash", "", "1234.50"]]);
  await goGateway(ui);
  await ui.key("k"); // Day Book
  await ui.page.locator("section.screen:visible tbody tr", { hasText: "Rent Expense" }).click();
  await ui.key("Enter");
  await expect(ui.page.locator(".voucher:visible")).toBeVisible();
  await ui.key("Alt+p");
  const doc = ui.page.locator(".invoice");
  await expect(doc).toBeVisible();
  await expect(doc).toContainText("PAYMENT VOUCHER");
  await expect(doc.locator("tr", { hasText: "Rent Expense" })).toContainText("1,234.50");
  await expect(doc.locator("tr", { hasText: "Cash" })).toContainText("1,234.50");
  await expect(doc).toContainText("Rupees One Thousand Two Hundred Thirty Four and Fifty Paise Only");
  await ui.shot("payment voucher print");

  await test.step("direct PDF export writes a real PDF of the voucher", async () => {
    const file = path.join(os.tmpdir(), `techomato-voucher-${Date.now()}.pdf`);
    // the same backend call Alt+S makes after the Save dialog (a native dialog cannot be driven here)
    await ui.page.evaluate((p) => (window as any).__TAURI_INTERNALS__.invoke("export_pdf", { path: p }), file);
    const bytes = fs.readFileSync(file);
    expect(bytes.subarray(0, 5).toString()).toBe("%PDF-");
    expect(bytes.length).toBeGreaterThan(2000);
    fs.rmSync(file);
  });
});
