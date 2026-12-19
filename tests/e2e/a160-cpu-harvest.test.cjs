"use strict";
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const {test} = require("node:test");
const {gunzipSync} = require("node:zlib");
const {chromium} = require("playwright-core");

const base = process.env.AGRICOLA_WEB_URL || "http://127.0.0.1:8787/";
const chrome = process.env.AGRICOLA_CHROME_BIN;
const save = gunzipSync(fs.readFileSync(path.join(
  __dirname, "fixtures", "a160-harvest-browser-save.json.gz",
)));

async function postFrom(page, endpoint, action) {
  const response = page.waitForResponse(r =>
    new URL(r.url()).pathname === endpoint && r.request().method() === "POST");
  await action();
  const result = await response;
  assert.equal(result.ok(), true, await result.text());
  const state = await result.json();
  await page.waitForFunction(() => !busy);
  return state;
}

function load(page, bytes) {
  return postFrom(page, "/api/load", () => page.locator("#loadGame").setInputFiles({
    name: "a160-harvest-synthetic.json", mimeType: "application/json", buffer: bytes,
  }));
}

test("A160: a real CPU Traveling Players last worker waits for the owner and manual harvest", async t => {
  const browser = await chromium.launch({
    ...(chrome ? {executablePath: chrome} : {channel: "chrome"}), headless: true,
  });
  t.after(() => browser.close());

  for (const buy of [false, true]) {
    await t.test(buy ? "buy vegetable" : "decline", async () => {
      const page = await browser.newPage({viewport: {width: 390, height: 850}, locale: "ja-JP"});
      try {
        await page.goto(base);
        await page.waitForFunction(() => !busy);
        const before = await load(page, save);
        assert.equal(before.public.round, 4);
        const market = page.locator('#actions button[data-space="resource_market"]');
        for (let i = 0; i < 8 && !await market.isVisible(); i++) {
          await page.locator("#actionNav").getByRole("button", {name: "次へ", exact: true}).click();
        }
        await market.click();
        const offer = await postFrom(page, "/api/play", () => page.locator("#confirm").click());
        assert.equal(offer.decision.source_card, "A160");
        assert.equal(offer.harvest, null);
        assert.match(await page.locator("#notice").textContent(), /リュート奏者/);

        let after = await postFrom(page, "/api/decision", () => page.getByRole("button", {
          name: buy ? "食料2で野菜1を買う" : "購入しない", exact: true,
        }).click());
        assert.equal(after.decision, null);
        assert.equal(after.harvest.preview.players[0].supply.vegetable, Number(buy));
        for (const phase of ["feeding", "breeding"]) {
          assert.equal(after.harvest.phase, phase);
          await page.getByRole("button", {name: "収穫の詳細を指定", exact: true}).click();
          after = await postFrom(page, "/api/harvest", () => page.locator("#confirm").click());
        }
        assert.equal(after.public.round, 5);
        const saved = await page.request.post(new URL("/api/save", base).href, {data: {}});
        assert.equal(saved.ok(), true, await saved.text());
        const restored = await load(page, Buffer.from((await saved.json()).save_text));
        assert.deepEqual(restored.public, after.public);
        assert.deepEqual(restored.hand, after.hand);
      } finally {
        await page.close();
      }
    });
  }
});
