import { test, expect, createCompany, goGateway } from "./fixtures";
import type { Locator } from "@playwright/test";

test("manufacturing: BOM, production at average cost, stock summary, shortage refused", async ({ ui }) => {
  const pick = async (input: Locator, name: string) => {
    await input.click(); await input.fill(name); await ui.page.waitForTimeout(150); await ui.key("Enter");
  };
  const lbl = (t: string) => ui.page.locator("label.field:visible", { hasText: t }).locator("input").first();
  await createCompany(ui);
  for (const [name, qty, rate] of [["Steel", "100", "50"], ["Chair", "", ""]]) {
    await ui.key("c");
    await ui.page.locator(".menu-item", { hasText: "Stock Item" }).click();
    await ui.field("Name", name);
    await pick(lbl("Units"), "Nos");
    if (qty) { await ui.field("Opening quantity", qty); await ui.field("Opening rate", rate); }
    await ui.accept();
    await goGateway(ui);
  }
  await ui.key("d"); await ui.key("i"); // Inventory Books
  await ui.key("m"); // Manufacturing
  const screen = ui.page.locator("section.screen:visible");
  await expect(screen).toContainText("No bills of material");
  await ui.key("Alt+c");
  await pick(lbl("Finished item"), "Chair");
  await ui.field("Quantity made per batch", "1");
  await pick(lbl("Component 1"), "Steel");
  await ui.field("Quantity 1", "2");
  await ui.shot("bom form");
  await ui.accept();
  await expect(screen).toContainText("Steel x 2");
  await ui.shot("bom list");

  const produce = async (qty: string) => {
    await ui.key("Enter");
    await ui.field("Quantity produced", qty);
    await ui.accept();
  };
  await produce("10"); // uses 20 Steel at 50.00 = 1,000.00
  await expect(ui.page.locator(".status")).toContainText("Produced 10");
  await test.step("shortage is refused", async () => {
    await produce("100"); // needs 200 Steel, only 80 left
    await expect(ui.page.locator(".status")).toContainText("Steel");
    await ui.key("Escape");
  });
  await goGateway(ui);
  await ui.key("s");
  const stock = ui.page.locator("section.screen:visible");
  await expect(stock.locator("tr", { hasText: "Steel" })).toContainText("4,000.00");
  await expect(stock.locator("tr", { hasText: "Chair" })).toContainText("1,000.00");
  await ui.shot("stock after production");
});
