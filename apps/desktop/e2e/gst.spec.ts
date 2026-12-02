import { test, expect, createCompany, createLedger, goGateway, postSalesInvoice } from "./fixtures";

test.describe("GST returns", () => {
  test("GSTR-1 and GSTR-3B agree with the invoices entered", async ({ ui }) => {
    await createCompany(ui, "E2E Traders", "27AABCT1332L1ZE");
    await createLedger(ui, "Acme Ltd", "Sundry Debtors", { "GSTIN/UIN": "27AAPFU0939F1ZV" });
    await createLedger(ui, "Sales Account", "Sales Accounts");

    await test.step("intra-state invoice: 10,000 @ 18% -> CGST 900 + SGST 900", async () => {
      await postSalesInvoice(ui, "Acme", "Sales Account", "10000", "18");
    });
    await test.step("inter-state invoice (Karnataka): 5,000 @ 12% -> IGST 600", async () => {
      await postSalesInvoice(ui, "Acme", "Sales Account", "5000", "12", "Karnataka (29)");
    });

    await test.step("GSTR-1 B2B lists both invoices with the right tax heads", async () => {
      await ui.key("d"); await ui.key("o"); await ui.key("g");
      await ui.key("Enter");
      const s = ui.page.locator("section.screen:visible");
      await expect(s).toContainText("GSTR-1");
      await ui.shot("GSTR-1 B2B");
      await expect(s).toContainText("B2B (2)");
      const rows = s.locator("tbody tr");
      await expect(rows).toHaveCount(2);
      const text = (await rows.allInnerTexts()).join("\n");
      expect(text).toContain("27AAPFU0939F1ZV");
      expect(text).toMatch(/10,000\.00/);
      expect(text).toMatch(/5,000\.00/);
      expect(text).toMatch(/900\.00/); // CGST and SGST of the first
      expect(text).toMatch(/600\.00/); // IGST of the second
    });

    await test.step("GSTR-3B outward tax totals: IGST 600, CGST 900, SGST 900", async () => {
      await ui.key("Escape");
      await ui.key("ArrowDown");
      await ui.key("Enter");
      const s = ui.page.locator("section.screen:visible");
      await expect(s).toContainText("GSTR-3B");
      await ui.shot("GSTR-3B");
      const t = await s.innerText();
      expect(t).toMatch(/15,000\.00/); // taxable value outward
      expect(t).toMatch(/600\.00/);
      expect(t).toMatch(/900\.00/);
    });

    await test.step("GSTR-1 JSON export is produced and valid JSON", async () => {
      await ui.key("Escape");
      const json = await ui.page.evaluate(async () => {
        const { invoke } = (window as any).__TAURI_INTERNALS__;
        return invoke("gstr1_json", { from: "2026-12-01", to: "2026-12-31" });
      });
      const parsed = JSON.parse(json.json);
      expect(parsed.gstin).toBeDefined();
      expect(JSON.stringify(parsed)).toContain("27AAPFU0939F1ZV");
    });
  });
});
