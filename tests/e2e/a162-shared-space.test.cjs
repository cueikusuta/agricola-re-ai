"use strict";
const {test} = require("node:test");
const assert = require("node:assert/strict");
const {connectBrowser} = require("./support/browser.cjs");
const {resetSession} = require("./support/session.cjs");

const baseUrl = process.env.AGRICOLA_WEB_URL || "http://127.0.0.1:8787/";
const chromeBin = process.env.AGRICOLA_CHROME_BIN;

test("A162: an occupied tile stays clickable only when the server offers it", async t => {
  await resetSession();
  const browser = await connectBrowser({
    ...(chromeBin ? {executablePath: chromeBin} : {channel: "chrome"}),
    headless: true,
  });
  t.after(() => browser.close());
  const page = await browser.newPage({viewport: {width: 1280, height: 800}, locale: "ja-JP"});
  await page.goto(baseUrl);
  await page.waitForFunction(() => state && !busy);
  const gap = "forest_clay_gap";
  // The engine fixture independently proves the A025 sharing rule. Exercise
  // the browser's rendering contract with the two possible server responses.
  const show = canShare => page.evaluate(({gap, canShare}) => {
    state.public.used = ["forest", gap];
    state.available = canShare ? [gap] : [];
    state.legal = state.available;
    renderActionBoard(state.available, new Set(state.legal), state.public);
  }, {gap, canShare});

  await show(true);
  const tile = page.locator('#actions .actionTile[data-space="forest_clay_gap"]');
  const button = tile.locator("button");
  assert.equal(await tile.locator(".tileMeta").textContent(), "使用済み・配置可能");
  assert.equal(await page.locator('#actions button[data-space="forest"]').count(), 0);
  await button.click();
  assert.equal(await page.locator("#nothing").inputValue(), "None");
  await page.locator("#cancel").click();
  await page.locator("#editor").waitFor({state: "hidden"});

  await show(false);
  assert.equal(await button.count(), 0);
  assert.equal(await tile.locator(".tileMeta").textContent(), "使用済み");
});
