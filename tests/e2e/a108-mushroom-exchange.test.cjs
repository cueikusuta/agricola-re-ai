"use strict";

const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const {test} = require("node:test");
const {gunzipSync} = require("node:zlib");
const {connectBrowser} = require("./support/browser.cjs");

const base = process.env.AGRICOLA_WEB_URL || "http://127.0.0.1:8787/";
const chrome = process.env.AGRICOLA_CHROME_BIN;
const saves = JSON.parse(gunzipSync(fs.readFileSync(
  path.join(__dirname, "fixtures", "a108-mushroom-saves.json.gz"),
)));

async function postFrom(page, endpoint, browserInput) {
  const pending = page.waitForResponse(r =>
    new URL(r.url()).pathname === endpoint && r.request().method() === "POST");
  await browserInput();
  const response = await pending;
  assert.equal(response.ok(), true, await response.text());
  const state = await response.json();
  await page.waitForFunction(() => !busy);
  return state;
}

function load(page, save) {
  return postFrom(page, "/api/load", () => page.locator("#loadGame").setInputFiles({
    name: "a108-synthetic.json",
    mimeType: "application/json",
    buffer: Buffer.from(save),
  }));
}

test("A108: the owner chooses an exchange before the turn or harvest continues", async t => {
  const browser = await connectBrowser({
    ...(chrome ? {executablePath: chrome} : {channel: "chrome"}),
    headless: true,
  });
  t.after(() => browser.close());

  for (const [key, width] of [["normal", 1280], ["harvest", 390]]) {
    await t.test(key, async () => {
      const page = await browser.newPage({viewport: {width, height: 850}, locale: "ja-JP"});
      try {
        await page.goto(base);
        await page.waitForFunction(() => !busy);
        const before = await load(page, saves[key]);
        const forest = page.locator('#actions button[data-space="forest"]');
        for (let i = 0; i < 8 && !await forest.isVisible(); i++) {
          await page.locator("#actionNav").getByRole("button", {name: "次へ", exact: true}).click();
        }
        await forest.click();
        const offered = await postFrom(page, "/api/play", () => page.locator("#confirm").click());
        assert.equal(offered.decision.type, "a108_exchange");
        assert.equal(offered.harvest, null);
        assert.match(await page.locator("#notice").textContent(), /キノコ探し.*木材1.*食料2/);

        const accept = key === "normal";
        let after = await postFrom(page, "/api/decision", () => page.getByRole("button", {
          name: accept ? "木材1を食料2に交換する" : "辞退する", exact: true,
        }).click());
        assert.equal(after.decision, null);
        if (accept) {
          const player = after.public.players[0];
          assert.equal(player.supply.food, before.public.players[0].supply.food + 2);
          assert.equal(player.supply.wood, before.public.players[0].supply.wood + 2);
          assert.equal(after.public.accumulations.forest, 4);
        } else {
          for (const phase of ["feeding", "breeding"]) {
            assert.equal(after.harvest.phase, phase);
            await page.getByRole("button", {name: "収穫の詳細を指定", exact: true}).click();
            after = await postFrom(page, "/api/harvest", () => page.locator("#confirm").click());
          }
          assert.equal(after.public.round, 5);
        }
        const saved = await page.request.post(new URL("/api/save", base).href, {data: {}});
        assert.equal(saved.ok(), true, await saved.text());
        const restored = await load(page, (await saved.json()).save_text);
        assert.deepEqual(restored.public, after.public);
        assert.deepEqual(restored.hand, after.hand);
      } finally {
        await page.close();
      }
    });
  }
});
