import { test, expect, createCompany, createLedger, goGateway, fillVoucher } from "./fixtures";
import type { Locator } from "@playwright/test";

async function pickIn(ui: Parameters<typeof goGateway>[0], input: Locator, name: string) {
  await input.click(); await input.fill(name); await ui.page.waitForTimeout(150); await ui.key("Enter");
}

test.describe("cost centres", () => {
  test("allocate an expense to a sub-centre, see it roll up, and keep it on alteration", async ({ ui }) => {
    await createCompany(ui);
    await createLedger(ui, "Rent Expense", "Indirect Expenses");
    await createLedger(ui, "Owner Capital", "Capital Account");

    await test.step("create Head Office and a sub-centre Branch", async () => {
      await ui.key("c"); await ui.key("e");
      await ui.field("Name", "Head Office");
      await ui.accept();
      await goGateway(ui);
      await ui.key("c"); await ui.key("e");
      await ui.field("Name", "Branch");
      await pickIn(ui, ui.page.locator("label.field:visible", { hasText: "Under" }).locator("input"), "Head Office");
      await ui.shot("sub-centre form");
      await ui.accept();
      await goGateway(ui);
    });

    await test.step("journal: Rent 5,000 to Branch; the cost centre box is only enabled on the expense line", async () => {
      await ui.key("F7");
      await fillVoucher(ui, [["Rent Expense", "5000", ""], ["Owner Capital", "", "5000"]]);
      const rows = ui.page.locator(".voucher:visible tbody tr");
      await expect(rows.nth(0).locator("select")).toBeEnabled();
      await expect(rows.nth(1).locator("select")).toBeDisabled();
      await rows.nth(0).locator("select").selectOption({ label: "Branch" });
      await ui.shot("cost centre chosen");
      await ui.accept();
      await expect(ui.page.locator(".status")).toContainText("saved");
      await goGateway(ui);
    });

    await test.step("summary: Branch 5,000 and Head Office (parent) 5,000", async () => {
      await ui.key("d"); await ui.key("s"); await ui.key("e");
      const s = ui.page.locator("section.screen:visible");
      await expect(s).toContainText("Cost Centre Summary");
      await ui.shot("cost centre summary");
      await expect(s.locator("tbody tr", { hasText: "Head Office / Branch" })).toContainText("5,000.00");
      await expect(s.locator("tbody tr").filter({ hasText: /^Head Office\s/ }).first()).toContainText("5,000.00");
      await ui.key("Enter");
      await expect(ui.page.locator("section.screen:visible")).toContainText("Rent Expense");
      await ui.shot("ledger-wise breakup");
    });

    await test.step("alter the voucher from the Day Book: the cost centre is still Branch", async () => {
      await goGateway(ui);
      await ui.key("k");
      await ui.key("Enter");
      const sel = ui.page.locator(".voucher:visible tbody tr").nth(0).locator("select");
      await expect(sel.locator("option:checked")).toHaveText("Branch");
      await ui.shot("altered voucher keeps its cost centre");
    });
  });
});

test.describe("foreign currency", () => {
  test("USD ledger: rate from the master, conversion, position report and revaluation", async ({ ui }) => {
    await createCompany(ui);

    await test.step("create USD and two rates (83.00 from April, 84.00 from December)", async () => {
      await ui.key("c"); await ui.key("y");
      await ui.field("Symbol", "USD");
      await ui.field("Formal name", "US Dollar");
      await ui.accept();
      await goGateway(ui);
      for (const [d, r] of [["1-4-2026", "83"], ["1-12-2026", "84"]]) {
        await ui.key("a"); await ui.key("y");
        await pickIn(ui, ui.page.locator("label.field:visible", { hasText: "Currency" }).locator("input"), "USD");
        await ui.key("Alt+c");
        await ui.field("Effective from", d);
        await ui.field("Rate", r);
        await ui.accept();
        await goGateway(ui);
      }
    });

    await createLedger(ui, "Acme Inc", "Sundry Debtors", { Currency: "USD" });
    await createLedger(ui, "Export Sales", "Sales Accounts");

    await test.step("journal dated 15-11-2026: USD 100 uses the 83.00 rate -> Rs 8,300.00", async () => {
      await ui.key("F7");
      await ui.key("F2");
      await ui.page.locator(".modal input").fill("15-11-2026");
      await ui.key("Enter");
      const v = ui.page.locator(".voucher:visible");
      const row0 = v.locator("tbody tr").nth(0);
      await pickIn(ui, row0.locator("input").first(), "Acme");
      await expect(row0.locator("input.rate")).toHaveValue("83.0000"); // prefilled from the rate master
      await row0.locator('input[data-line="0"]').nth(0).fill("100");
      await expect(row0).toContainText("8,300.00");
      const row1 = v.locator("tbody tr").nth(1);
      await pickIn(ui, row1.locator("input").first(), "Export Sales");
      await expect(row1.locator('input[data-line="1"]').nth(1)).toHaveValue("8,300.00"); // balancing prefill in Rs
      await ui.shot("USD line converted");
      await ui.accept();
      await expect(ui.page.locator(".status")).toContainText("saved");
      await goGateway(ui);
    });

    await test.step("a foreign line without a rate is refused", async () => {
      await ui.key("F7");
      const v = ui.page.locator(".voucher:visible");
      const row0 = v.locator("tbody tr").nth(0);
      await pickIn(ui, row0.locator("input").first(), "Acme");
      await row0.locator("input.rate").fill("");
      await row0.locator('input[data-line="0"]').nth(0).fill("10");
      await ui.accept();
      await expect(ui.page.locator(".status")).toContainText(/exchange rate/i);
      await ui.shot("missing rate refused");
      await goGateway(ui);
    });

    await test.step("position report: USD 100.00 Dr, book 8,300.00, closing rate 84.00 -> 8,400.00, difference 100.00", async () => {
      await ui.key("d"); await ui.key("s"); await ui.key("x");
      const s = ui.page.locator("section.screen:visible");
      await expect(s).toContainText("Foreign Currency Position");
      await ui.shot("foreign currency position");
      const row = s.locator("tbody tr", { hasText: "Acme Inc" });
      await expect(row).toContainText("100.00 USD Dr");
      await expect(row).toContainText("8,300.00");
      await expect(row).toContainText("84.0000");
      await expect(row).toContainText("8,400.00");
      await expect(row).toContainText("100.00");
    });
  });
});
