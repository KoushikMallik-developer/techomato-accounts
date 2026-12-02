import { test, expect, createCompany, goGateway } from "./fixtures";

test.describe("users and permissions", () => {
  test("enable security, log out, wrong password fails, owner can log back in, data-entry user is restricted", async ({ ui }) => {
    await createCompany(ui);

    await test.step("enable security by creating the Owner", async () => {
      await ui.key("u"); await ui.key("y"); // Users & Security
      await ui.key("e");
      await ui.field("User name", "owner");
      await ui.field("Password", "Correct-Horse-1");
      await ui.field("Repeat password", "Correct-Horse-1");
      await ui.shot("owner form");
      await ui.accept();
      await ui.shot("security enabled");
    });

    await test.step("mismatched passwords are refused", async () => {
      await goGateway(ui);
      await ui.key("u"); await ui.key("y");
      await ui.key("c");
      await ui.field("User name", "clerk");
      await ui.field("Role", "DataEntry");
      await ui.field("Password", "Clerk-Pass-123");
      await ui.field("Repeat password", "Different-123");
      await ui.accept();
      await expect(ui.page.locator(".status")).toContainText(/match|same|differ/i);
      await ui.field("Repeat password", "Clerk-Pass-123");
      await ui.accept();
      await ui.shot("clerk created");
    });

    await test.step("log out; wrong password is refused", async () => {
      await goGateway(ui);
      await ui.key("w");
      await expect(ui.page.locator("body")).toContainText("Password");
      await ui.field("User name", "owner");
      await ui.field("Password", "wrong-password");
      await ui.key("Enter");
      await ui.key("Enter");
      await ui.shot("wrong password");
      await expect(ui.page.locator("body")).not.toContainText("Gateway of Techomato" + "\nMasters");
      await expect(ui.page.locator(".status")).toContainText(/incorrect|invalid|wrong|failed/i);
    });

    await test.step("data-entry user cannot open reports", async () => {
      await ui.field("User name", "clerk");
      await ui.field("Password", "Clerk-Pass-123");
      await ui.key("Enter");
      await ui.key("Enter");
      await expect(ui.page.locator(".menu-item", { hasText: "Display More Reports" })).toHaveClass(/disabled/);
      await expect(ui.page.locator(".menu-item", { hasText: "More Utilities" }).first()).toBeVisible();
      await ui.shot("clerk gateway: reports disabled");
      await ui.key("d");
      await expect(ui.page.locator("section.screen:visible")).not.toContainText("Particulars");
    });

    await test.step("the owner can log back in and reports are enabled", async () => {
      await ui.key("w");
      await ui.field("User name", "owner");
      await ui.field("Password", "Correct-Horse-1");
      await ui.key("Enter");
      await ui.key("Enter");
      await expect(ui.page.locator(".menu-item", { hasText: "Display More Reports" })).not.toHaveClass(/disabled/);
      await ui.key("d");
      await expect(ui.page.locator("section.screen:visible")).toContainText("Trial Balance");
      await ui.shot("owner back in, trial balance opens");
    });
  });
});
