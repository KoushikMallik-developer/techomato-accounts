import { test, expect, createCompany, createLedger, goGateway, postVoucher } from "./fixtures";

test.describe("accounting books", () => {
  test("company, ledgers, journal voucher, trial balance", async ({ ui }) => {
    await test.step("create the company", async () => { await createCompany(ui); await ui.shot("gateway"); });
    await test.step("create ledgers", async () => {
      await createLedger(ui, "Rent Expense", "Indirect Expenses");
      await createLedger(ui, "Owner Capital", "Capital Account");
      await ui.shot("ledgers created");
    });
    await test.step("post a balanced journal (F7)", async () => {
      await postVoucher(ui, "F7", [["Rent Expense", "5000", ""], ["Owner Capital", "", "5000"]]);
      await ui.shot("journal posted");
      await goGateway(ui);
    });
    await test.step("trial balance shows both ledgers and balances", async () => {
      await ui.key("d"); await ui.key("t");
      await expect(ui.page.locator("body")).toContainText("Trial Balance");
      await ui.shot("trial balance");
      const t = await ui.page.locator("section.screen:visible").innerText();
      expect(t).toContain("Indirect Expenses");
      expect(t).toContain("Capital Account");
      expect(t).toMatch(/5,000\.00/);
    });
  });

  test("an unbalanced journal is refused and nothing is posted", async ({ ui }) => {
    await createCompany(ui);
    await createLedger(ui, "Rent Expense", "Indirect Expenses");
    await createLedger(ui, "Owner Capital", "Capital Account");
    await ui.key("F7");
    const { fillVoucher } = await import("./fixtures");
    await fillVoucher(ui, [["Rent Expense", "5000", ""], ["Owner Capital", "", "4000"]]);
    await ui.shot("unbalanced entry");
    await ui.key("Control+a");
    await ui.key("Enter");
    await ui.shot("refused");
    await expect(ui.page.locator(".status")).toContainText(/balance|differ|Debit|Credit|equal/i);
    await goGateway(ui);
    await ui.key("k"); // Day Book
    await ui.shot("day book is empty");
    await expect(ui.page.locator("section.screen:visible")).not.toContainText("Journal");
  });
});
