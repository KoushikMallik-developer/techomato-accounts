import { test, expect, createCompany, createLedger, goGateway, postVoucher } from "./fixtures";

test.describe("year-end close", () => {
  test("close locks the year, blocks new entries, and reopen undoes it", async ({ ui }) => {
    await createCompany(ui);
    await createLedger(ui, "Rent Expense", "Indirect Expenses");
    await createLedger(ui, "Owner Capital", "Capital Account");
    await postVoucher(ui, "F6", [["Cash", "50000", ""], ["Owner Capital", "", "50000"]]);
    await goGateway(ui);
    await ui.key("u"); await ui.key("f"); // Year-End Close
    const screen = ui.page.locator("section.screen:visible");
    await expect(screen).toContainText("Financial Years");
    await expect(screen.locator("tbody tr").first()).toContainText("Open");
    await ui.shot("year open");
    await ui.key("Enter");
    await expect(ui.page.locator(".modal")).toContainText("Close year ending");
    await ui.shot("close confirmation");
    await ui.key("Enter");
    await expect(screen.locator("tbody tr").first()).toContainText("Closed by", { timeout: 15000 });
    await ui.shot("year closed");
    await test.step("entries in the closed year are rejected", async () => {
      await goGateway(ui);
      await postVoucher(ui, "F5", [["Rent Expense", "100", ""], ["Cash", "", "100"]]);
      await expect(ui.page.locator(".status")).toContainText("locked");
    });
    await test.step("reopen lifts the lock", async () => {
      await goGateway(ui);
      await ui.key("u"); await ui.key("f");
      await ui.key("Alt+r");
      await ui.key("Enter");
      await expect(screen.locator("tbody tr").first()).toContainText("Open", { timeout: 15000 });
      await ui.shot("year reopened");
    });
  });
});
