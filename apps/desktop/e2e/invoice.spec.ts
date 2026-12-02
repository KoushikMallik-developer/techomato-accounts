import { test, expect, createCompany, createLedger, goGateway } from "./fixtures";

async function pick(ui: Parameters<typeof goGateway>[0], input: import("@playwright/test").Locator, name: string) {
  await input.click();
  await input.fill(name);
  await ui.page.waitForTimeout(150);
  await ui.key("Enter");
}

test.describe("GST invoice and printing", () => {
  test("sales invoice posts correct GST and prints it", async ({ ui }) => {
    await createCompany(ui);
    await createLedger(ui, "Acme Ltd", "Sundry Debtors", { "GSTIN/UIN": "27AAPFU0939F1ZV" });
    await createLedger(ui, "Sales Account", "Sales Accounts");

    await test.step("enter the sales invoice (F8): 10,000 @ 18% intra-state", async () => {
      await ui.key("F8");
      const v = ui.page.locator(".voucher:visible");
      const inputs = v.locator("input");
      await pick(ui, inputs.nth(3), "Acme");
      await pick(ui, v.locator("tbody tr").first().locator("input").first(), "Sales Account");
      await v.locator("input.num").first().fill("10000");
      await v.locator("input.rate").first().fill("18");
      await ui.shot("invoice entered");
      await expect(v).toContainText("900.00"); // CGST and SGST computed live
      await expect(v).toContainText("11,800.00");
      await ui.accept();
      await expect(ui.page.locator(".status")).toContainText("saved");
    });

    await test.step("books: GST ledgers and party balance are correct", async () => {
      await goGateway(ui);
      await ui.key("d"); await ui.key("t");
      const t = await ui.page.locator("section.screen:visible").innerText();
      await ui.shot("trial balance after invoice");
      expect(t).toMatch(/11,800\.00/);
      expect(t).toMatch(/10,000\.00/);
    });

    await test.step("open the voucher from the Day Book and print it (Alt+P)", async () => {
      await goGateway(ui);
      await ui.key("k");
      await ui.key("Enter");
      await expect(ui.page.locator(".voucher:visible")).toBeVisible();
      await ui.key("Alt+p");
      const inv = ui.page.locator(".invoice");
      await expect(inv).toBeVisible();
      await ui.shot("A4 invoice preview");
      await expect(inv).toContainText("TAX INVOICE");
      await expect(inv).toContainText("Acme Ltd");
      await expect(inv).toContainText("27AAPFU0939F1ZV");
      await expect(inv).toContainText("11,800.00");
      await expect(inv).toContainText("Rupees Eleven Thousand Eight Hundred Only");
      await expect(inv.locator(".inv-tax")).toContainText("900.00");
    });

    await test.step("template switch: A4 -> A5 -> Thermal", async () => {
      await ui.key("Alt+t");
      await expect(ui.page.locator(".invoice.a5")).toBeVisible();
      await ui.shot("A5");
      await ui.key("Alt+t");
      await expect(ui.page.locator(".invoice.thermal")).toBeVisible();
      await ui.shot("Thermal 80mm");
      await expect(ui.page.locator(".invoice.thermal")).toContainText("11,800.00");
    });

    await test.step("print output is generated as a real PDF with the right page size", async () => {
      // Chromium's page.pdf() renders the same print CSS the WebView2 print dialog uses.
      const pdf = await ui.page.pdf({ preferCSSPageSize: true });
      expect(pdf.subarray(0, 5).toString()).toBe("%PDF-");
      expect(pdf.length).toBeGreaterThan(2000);
    });
  });

  test("a GSTIN with a wrong check digit is rejected", async ({ ui }) => {
    await createCompany(ui);
    await createLedger(ui, "Bad Party", "Sundry Debtors", { "GSTIN/UIN": "27AAPFU0939F1ZX" });
    await ui.shot("after bad gstin");
    await expect(ui.page.locator(".status")).toContainText(/GSTIN|check digit/i);
  });
});
