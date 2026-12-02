import { test, expect, createCompany, createLedger, goGateway, postVoucher, fillVoucher } from "./fixtures";

test("Display More Reports follows Tally's nesting: registers, statistics, cash/bank, optional vouchers", async ({ ui }) => {
  await createCompany(ui);
  await createLedger(ui, "Rent Expense", "Indirect Expenses");
  await createLedger(ui, "Owner Capital", "Capital Account");
  await postVoucher(ui, "F6", [["Cash", "5000", ""], ["Owner Capital", "", "5000"]]);
  await goGateway(ui);
  await postVoucher(ui, "F5", [["Rent Expense", "1200", ""], ["Cash", "", "1200"]]);
  await goGateway(ui);
  await ui.key("F5"); // an optional payment: kept, but not in the books
  await fillVoucher(ui, [["Rent Expense", "700", ""], ["Cash", "", "700"]]);
  await ui.key("Control+l");
  await expect(ui.page.locator(".v-flags:visible")).toContainText("Optional");
  await ui.accept();
  await goGateway(ui);

  const s = ui.page.locator("section.screen:visible");
  await test.step("Account Books > Payment Register counts the month", async () => {
    await ui.key("d"); await ui.key("a"); await ui.key("y");
    await expect(s.locator("tbody tr").first()).toContainText("2"); // two payments (one optional)
    await ui.key("Escape"); await ui.key("Escape"); await ui.key("Escape");
  });
  await test.step("Account Books > Cash/Bank Book shows cash with the optional voucher left out", async () => {
    await ui.key("d"); await ui.key("a"); await ui.key("b");
    await expect(s.locator("tbody tr", { hasText: "Cash" }).first()).toContainText("3,800.00");
    await ui.key("Escape"); await ui.key("Escape"); await ui.key("Escape");
  });
  await test.step("Statements of Accounts > Statistics counts vouchers", async () => {
    await ui.key("d"); await ui.key("s"); await ui.key("t");
    await expect(s.locator("tbody tr", { hasText: "Receipt" }).first()).toContainText("1");
    await ui.key("Escape"); await ui.key("Escape"); await ui.key("Escape");
  });
  await test.step("Exception Reports > Optional Vouchers lists only the optional one", async () => {
    await ui.key("d"); await ui.key("x"); await ui.key("o");
    await expect(s.locator("tbody tr", { hasText: "Rent Expense" })).toHaveCount(1);
    await expect(s.locator("tbody tr", { hasText: "Rent Expense" })).toContainText("700.00");
  });
});

test("inventory and verification statements open and balance", async ({ ui }) => {
  await createCompany(ui);
  await createLedger(ui, "Owner Capital", "Capital Account");
  await postVoucher(ui, "F6", [["Cash", "5000", ""], ["Owner Capital", "", "5000"]]);
  await goGateway(ui);
  const s = ui.page.locator("section.screen:visible");
  await ui.key("d"); await ui.key("v"); await ui.key("d"); await ui.key("1");
  await expect(s).toContainText("the books balance");
  await ui.key("Escape"); await ui.key("Escape"); await ui.key("Escape"); await ui.key("Escape");
  await ui.key("d"); await ui.key("i"); await ui.key("r");
  await expect(s).toContainText("Stock Group Summary");
  await ui.key("Escape"); await ui.key("Escape"); await ui.key("Escape");
  await ui.key("d"); await ui.key("f");
  await expect(s).toContainText("Wkg Cap Increase");
});

test("Group Vouchers lists vouchers that touch the group", async ({ ui }) => {
  await createCompany(ui);
  await createLedger(ui, "Owner Capital", "Capital Account");
  await createLedger(ui, "Rent Expense", "Indirect Expenses");
  await postVoucher(ui, "F6", [["Cash", "5000", ""], ["Owner Capital", "", "5000"]]);
  await goGateway(ui);
  await postVoucher(ui, "F5", [["Rent Expense", "100", ""], ["Owner Capital", "", "100"]]); // no cash
  await goGateway(ui);
  await ui.key("d"); await ui.key("a"); await ui.key("v");
  const pick = ui.page.locator("section.screen:visible input").first();
  await pick.click(); await pick.fill("Cash-in-Hand"); await ui.page.waitForTimeout(150); await ui.key("Enter");
  const rows = ui.page.locator("section.screen:visible tbody tr");
  await expect(rows.filter({ hasText: "Receipt" })).toHaveCount(1);
  await expect(rows.filter({ hasText: "Payment" })).toHaveCount(0);
});
