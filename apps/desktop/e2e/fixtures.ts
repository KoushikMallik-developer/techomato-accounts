import { test as base, chromium, Page, expect } from "@playwright/test";
import { spawn, execSync, ChildProcess } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";

const EXE = path.resolve(process.cwd(), "../../target/debug/techomato-accounts.exe");
const PORT = 9333;
const SLOW = Number(process.env.SLOW ?? 350); // ms pause after each action so a human can follow

async function waitForCdp(): Promise<void> {
  for (let i = 0; i < 120; i++) {
    try { if ((await fetch(`http://127.0.0.1:${PORT}/json/version`)).ok) return; } catch { /* not up yet */ }
    await new Promise((r) => setTimeout(r, 500));
  }
  throw new Error("The app did not expose its debug port. Is the debug build current (cargo build -p techomato-accounts)?");
}

export interface Ui {
  page: Page;
  dataDir: string;
  /** Pause so the action is visible, then attach a screenshot to the report. */
  shot(name: string): Promise<void>;
  key(k: string): Promise<void>;
  type(text: string): Promise<void>;
  /** Fill the form field with this label. */
  field(label: string, value: string): Promise<void>;
  /** Press Ctrl+A, then confirm the "Accept?" prompt. */
  accept(): Promise<void>;
  text(): Promise<string>;
}

export const test = base.extend<{ ui: Ui }>({
  ui: async ({}, use, testInfo) => {
    const dataDir = fs.mkdtempSync(path.join(os.tmpdir(), "techomato-e2e-"));
    const proc: ChildProcess = spawn(EXE, [], {
      env: {
        ...process.env,
        TECHOMATO_DATA_DIR: dataDir,
        WEBVIEW2_USER_DATA_FOLDER: path.join(dataDir, "webview"),
        WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${PORT}`,
      },
      stdio: "ignore",
    });
    await waitForCdp();
    const browser = await chromium.connectOverCDP(`http://127.0.0.1:${PORT}`);
    const ctx = browser.contexts()[0];
    const find = () => ctx.pages().find((p) => p.url().startsWith("http://localhost:1420"));
    for (let i = 0; i < 100 && !find(); i++) await new Promise((r) => setTimeout(r, 300));
    const page = find();
    if (!page) throw new Error("App window never loaded http://localhost:1420 (is Vite running?)");
    await page.waitForSelector("#root *", { timeout: 20_000 });
    const pause = () => page.waitForTimeout(SLOW);
    const ui: Ui = {
      page, dataDir,
      shot: async (name) => {
        await pause();
        await testInfo.attach(name, { body: await page.screenshot(), contentType: "image/png" });
      },
      key: async (k) => { await page.keyboard.press(k); await pause(); },
      type: async (t) => { await page.keyboard.type(t, { delay: 30 }); await pause(); },
      field: async (label, value) => {
        const input = page.locator("label.field:visible", { hasText: label }).locator("input, select, textarea").first();
        if ((await input.evaluate((e) => e.tagName)) === "SELECT") {
          const v = await input.locator("option", { hasText: value }).first().getAttribute("value");
          await input.selectOption(v ?? value);
        }
        else await input.fill(value);
        await pause();
      },
      accept: async () => {
        await page.keyboard.press("Control+a");
        await expect(page.locator(".modal")).toContainText("Accept?");
        await pause();
        await page.keyboard.press("Enter");
        await pause();
      },
      text: async () => (await page.locator("body").innerText()) ?? "",
    };
    await use(ui);
    await browser.close().catch(() => {});
    try { execSync(`taskkill /PID ${proc.pid} /T /F`, { stdio: "ignore" }); } catch { /* already gone */ }
    await new Promise((r) => setTimeout(r, 800)); // let Windows release file locks
    try { fs.rmSync(dataDir, { recursive: true, force: true, maxRetries: 5, retryDelay: 400 }); } catch { /* temp dir; OS cleans it */ }
  },
});
export { expect };

/** Create a company from the first-run screen; ends on the Gateway. */
export async function createCompany(ui: Ui, name = "E2E Traders", gstin = "") {
  await expect(ui.page.locator("body")).toContainText("Welcome to Techomato Accounts");
  await ui.key("c");
  await ui.field("Company name", name);
  await ui.field("State", "Maharashtra");
  if (gstin) await ui.field("GSTIN/UIN", gstin);
  await ui.field("Financial year beginning from", "1-4-2026");
  await ui.field("Books beginning from", "1-4-2026");
  await ui.accept();
  await expect(ui.page.locator("body")).toContainText("Gateway of Techomato");
}

/** Gateway -> Create -> Ledger, fill the form, accept, return to the Gateway. */
export async function createLedger(ui: Ui, name: string, under: string, extra: Record<string, string> = {}) {
  await ui.key("c");
  await ui.key("l");
  await expect(ui.page.locator("label.field:visible", { hasText: "Under" })).toBeVisible();
  await ui.field("Name", name);
  const picker = ui.page.locator("label.field:visible", { hasText: "Under" }).locator("input").first();
  await picker.click();
  await picker.fill(under);
  await ui.page.waitForTimeout(150);
  await ui.key("Enter");
  for (const [label, value] of Object.entries(extra)) await ui.field(label, value);
  await ui.accept();
  await goGateway(ui);
}

/** Esc back until only the Gateway remains in the breadcrumb. */
export async function goGateway(ui: Ui) {
  for (let i = 0; i < 8; i++) {
    const crumbs = (await ui.page.locator(".crumbs").innerText()).replace(/\s+/g, " ").trim();
    if (/Gateway of Techomato$/.test(crumbs)) return;
    await ui.key("Escape");
    // "Quit without saving?" style prompts: confirm
    if (await ui.page.locator(".modal").count()) await ui.key("Enter");
  }
  throw new Error("Could not get back to the Gateway");
}

/** Enter a voucher on the open voucher screen. Each line: [ledger, debit, credit] (amounts as typed). */
export async function fillVoucher(ui: Ui, lines: [string, string, string][]) {
  const v = ui.page.locator(".voucher:visible");
  await expect(v).toBeVisible();
  const pick = async (picker: import("@playwright/test").Locator, name: string) => {
    await picker.click(); await picker.fill(name); await ui.page.waitForTimeout(150); await ui.key("Enter");
  };
  const ps = await v.getAttribute("data-pside");
  if (ps) {
    // Single-entry layout (Payment/Receipt/Contra): one Account line, the rest are particulars.
    const accIdx = lines.findIndex(([, dr, cr]) => (ps === "dr" ? cr : dr));
    await pick(v.locator(".v-account input").first(), lines[accIdx][0]);
    let row = 0;
    for (const [i, [ledger, dr, cr]] of lines.entries()) {
      if (i === accIdx) continue;
      await pick(v.locator("tbody tr").nth(row).locator("input").first(), ledger);
      await v.locator(`input[data-line="${row}"]`).fill(ps === "dr" ? dr : cr);
      await ui.page.waitForTimeout(150);
      row++;
    }
    return;
  }
  for (const [i, [ledger, dr, cr]] of lines.entries()) {
    const picker = v.locator("tbody tr").nth(i).locator("input").first();
    await pick(picker, ledger);
    const amt = v.locator(`input[data-line="${i}"]`);
    if (dr) await amt.nth(0).fill(dr);
    if (cr) await amt.nth(1).fill(cr);
    await ui.page.waitForTimeout(150);
  }
}

/** Open a voucher type from the Gateway with its function key, fill and accept it. */
export async function postVoucher(ui: Ui, fkey: string, lines: [string, string, string][]) {
  await ui.key(fkey);
  await fillVoucher(ui, lines);
  await ui.accept();
}

/** Post a sales invoice from the Gateway via F8. `pos` optionally changes the place of supply. */
export async function postSalesInvoice(ui: Ui, party: string, saleLedger: string, taxable: string, gstPct: string, pos?: string) {
  await ui.key("F8");
  const v = ui.page.locator(".voucher:visible");
  const pick = async (input: import("@playwright/test").Locator, name: string) => {
    await input.click(); await input.fill(name); await ui.page.waitForTimeout(150); await ui.key("Enter");
  };
  await pick(v.locator("input").nth(3), party);
  if (pos) await v.locator("select").first().selectOption({ label: pos });
  await pick(v.locator("tbody tr").first().locator("input").first(), saleLedger);
  await v.locator("input.num").first().fill(taxable);
  await v.locator("input.rate").first().fill(gstPct);
  await ui.accept();
  await expect(ui.page.locator(".status")).toContainText("saved");
  await goGateway(ui);
}
