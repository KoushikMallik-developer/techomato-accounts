import { test, expect, createCompany, createLedger, goGateway } from "./fixtures";
import type { Locator } from "@playwright/test";

test.describe("inventory", () => {
  test("stock item, item invoice, stock summary and the negative-stock guard", async ({ ui }) => {
    const pick = async (input: Locator, name: string) => {
      await input.click(); await input.fill(name); await ui.page.waitForTimeout(150); await ui.key("Enter");
    };
    const stock = async () => {
      await goGateway(ui);
      await ui.key("s");
      const s = ui.page.locator("section.screen:visible");
      await expect(s).toContainText("Stock Summary");
      return s;
    };

    // Item mode is the default once stock items exist; toggle only if the accounting table is showing.
    const itemMode = async () => {
      if (!(await ui.page.locator(".voucher:visible .v-lines.items").count())) await ui.key("Control+h");
      await expect(ui.page.locator(".voucher:visible .v-lines.items")).toBeVisible();
    };
    await createCompany(ui);
    await createLedger(ui, "Acme Ltd", "Sundry Debtors");
    await createLedger(ui, "Sales Account", "Sales Accounts");

    await test.step("create stock item Widget: opening 10 Nos @ 100", async () => {
      await ui.key("c");
      await ui.page.locator(".menu-item", { hasText: "Stock Item" }).click();
      await ui.field("Name", "Widget");
      await pick(ui.page.locator("label.field:visible", { hasText: "Units" }).locator("input"), "Nos");
      await ui.field("GST rate %", "18");
      await ui.field("Opening quantity", "10");
      await ui.field("Opening rate", "100");
      await ui.shot("stock item form");
      await ui.accept();
      await goGateway(ui);
    });

    await test.step("stock summary shows 10 Nos worth 1,000.00", async () => {
      const s = await stock();
      await ui.shot("opening stock");
      await expect(s).toContainText("Widget");
      await expect(s).toContainText("1,000.00");
    });

    await test.step("sell 4 Nos @ 150 as an item invoice (Ctrl+H)", async () => {
      await goGateway(ui);
      await ui.key("F8");
      await itemMode();
      const v = ui.page.locator(".voucher:visible");
      await pick(v.locator("input").nth(3), "Acme");
      const row = v.locator(".v-lines.items tbody tr").first().locator("input");
      await pick(row.nth(0), "Widget");
      await row.nth(1).fill("4");
      await row.nth(2).fill("150");
      await ui.shot("item invoice");
      await expect(v).toContainText("600.00");
      await ui.accept();
      await expect(ui.page.locator(".status")).toContainText("saved");
    });

    await test.step("stock falls to 6 Nos; value at average cost 600.00", async () => {
      const s = await stock();
      await ui.shot("after sale");
      const row = s.locator("tbody tr", { hasText: "Widget" });
      await expect(row).toContainText("6");
      await expect(row).toContainText("600.00");
    });

    await test.step("selling more than is in stock is refused", async () => {
      await goGateway(ui);
      await ui.key("F8");
      await itemMode();
      const v = ui.page.locator(".voucher:visible");
      await pick(v.locator("input").nth(3), "Acme");
      const row = v.locator(".v-lines.items tbody tr").first().locator("input");
      await pick(row.nth(0), "Widget");
      await row.nth(1).fill("50");
      await row.nth(2).fill("150");
      await ui.accept();
      await ui.shot("negative stock refused");
      await expect(ui.page.locator(".status")).toContainText(/negative|stock|insufficient/i);
      const s = await stock();
      await expect(s.locator("tbody tr", { hasText: "Widget" })).toContainText("6");
    });
  });
});
