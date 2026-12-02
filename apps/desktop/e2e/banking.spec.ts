import { test, expect, createCompany, createLedger, goGateway, postVoucher, fillVoucher } from "./fixtures";

async function openBank(ui: Parameters<typeof goGateway>[0], menuKey: string) {
  await ui.key("n"); // Banking
  await ui.key(menuKey);
  const picker = ui.page.locator("label.field:visible", { hasText: "Bank ledger" }).locator("input");
  await picker.click();
  await picker.fill("HDFC");
  await ui.page.waitForTimeout(150);
  await ui.key("Enter");
}

test.describe("banking", () => {
  test("reconciliation: toggling cleared moves the bank balance", async ({ ui }) => {
    await createCompany(ui);
    await createLedger(ui, "HDFC Bank", "Bank Accounts");
    await createLedger(ui, "Rent Expense", "Indirect Expenses");
    await postVoucher(ui, "F6", [["HDFC Bank", "10000", ""], ["Cash", "", "10000"]]);
    await goGateway(ui);
    await postVoucher(ui, "F5", [["Rent Expense", "1200", ""], ["HDFC Bank", "", "1200"]]);
    await goGateway(ui);
    await openBank(ui, "r");
    const screen = ui.page.locator("section.screen:visible");
    await expect(screen).toContainText("Bank Reconciliation");
    await ui.shot("nothing cleared yet");
    const bal = (label: string) => screen.locator("tr", { hasText: label }).locator("td.num").innerText();
    expect(await bal("Balance as per books")).toContain("8,800.00");
    expect(await bal("deposits not yet in bank")).toContain("10,000.00");
    expect(await bal("payments not yet presented")).toContain("1,200.00");
    expect(await bal("Balance as per bank")).toContain("0.00");
    await test.step("Enter on the deposit marks it cleared", async () => {
      await ui.key("Enter");
      await ui.shot("deposit cleared");
      expect(await bal("deposits not yet in bank")).toContain("0.00");
      expect(await bal("Balance as per bank")).toContain("10,000.00");
    });
    await test.step("Enter again undoes it", async () => {
      await ui.key("Enter");
      expect(await bal("Balance as per bank")).toContain("0.00");
    });
  });

  test("cheque register: add a post-dated cheque and mark it bounced", async ({ ui }) => {
    await createCompany(ui);
    await createLedger(ui, "HDFC Bank", "Bank Accounts");
    await openBank(ui, "c");
    const screen = ui.page.locator("section.screen:visible");
    await expect(screen).toContainText("Cheque Register");
    await ui.key("Alt+c");
    await ui.field("Cheque number", "000123");
    await ui.field("Cheque date", "15-1-2027");
    await ui.field("Amount", "2500");
    await ui.field("Party", "Landlord");
    await ui.shot("cheque form");
    await ui.accept();
    await expect(screen).toContainText("000123");
    await expect(screen).toContainText("Post-dated");
    await ui.shot("post-dated");
    await test.step("print the cheque leaf", async () => {
      await ui.key("Alt+p");
      const chq = ui.page.locator(".cheque");
      await expect(chq).toBeVisible();
      await expect(chq).toContainText("A/C PAYEE");
      await expect(chq).toContainText("Landlord");
      await expect(chq).toContainText("2,500.00");
      await expect(chq).toContainText("Two Thousand Five Hundred");
      await expect(chq).toContainText("15012027");
      await ui.shot("cheque print");
      await ui.key("Escape");
    });
    await ui.key("Alt+b");
    await expect(screen).toContainText("Bounced");
    await ui.shot("bounced");
    // same number again is rejected
    await ui.key("Alt+c");
    await ui.field("Cheque number", "000123");
    await ui.field("Cheque date", "15-1-2027");
    await ui.field("Amount", "1");
    await ui.accept();
    await expect(ui.page.locator(".status")).toContainText("already registered");
  });

  test("period lock blocks entries on or before the lock date", async ({ ui }) => {
    await createCompany(ui);
    await createLedger(ui, "Rent Expense", "Indirect Expenses");
    await createLedger(ui, "Owner Capital", "Capital Account");
    await ui.key("n");
    await ui.key("l");
    await ui.field("Lock entries up to", "30-11-2026");
    await ui.accept();
    await expect(ui.page.locator(".status")).toContainText("locked up to");
    await goGateway(ui);
    await test.step("an entry dated inside the locked period is refused", async () => {
      await ui.key("F7");
      await ui.key("F2");
      await ui.page.locator(".modal input").fill("15-11-2026");
      await ui.key("Enter");
      await expect(ui.page.locator(".v-head:visible input").last()).toHaveValue("15-Nov-2026");
      await fillVoucher(ui, [["Rent Expense", "100", ""], ["Owner Capital", "", "100"]]);
      await ui.accept();
      await ui.shot("locked");
      await expect(ui.page.locator(".status")).toContainText("locked");
      await goGateway(ui);
    });
    await test.step("an entry after the lock date is accepted", async () => {
      await postVoucher(ui, "F7", [["Rent Expense", "100", ""], ["Owner Capital", "", "100"]]);
      await goGateway(ui);
      await ui.key("k");
      await expect(ui.page.locator("section.screen:visible")).toContainText("Journal");
      await ui.shot("day book shows the journal");
    });
  });
});
