"use strict";

const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const {test} = require("node:test");
const {gunzipSync} = require("node:zlib");
const {connectBrowser} = require("./support/browser.cjs");

const base = process.env.AGRICOLA_WEB_URL || "http://127.0.0.1:8787/";
const chrome = process.env.AGRICOLA_CHROME_BIN;
const fixtures = JSON.parse(gunzipSync(fs.readFileSync(
  path.join(__dirname, "fixtures", "d091-browser-saves.json.gz"),
)));

async function json(response) {
  assert.equal(response.ok(), true, await response.text());
  return response.json();
}

function posted(page, endpoint) {
  return page.waitForResponse(r =>
    new URL(r.url()).pathname === endpoint && r.request().method() === "POST");
}

async function afterInput(page, endpoint, input) {
  const sent = posted(page, endpoint);
  await input();
  const snapshot = await json(await sent);
  await page.waitForFunction(() => !busy);
  return snapshot;
}

async function load(page, save) {
  await page.waitForFunction(() => !busy);
  return afterInput(page, "/api/load", () => page.locator("#loadGame").setInputFiles({
    name: "d091-synthetic.json",
    mimeType: "application/json",
    buffer: Buffer.from(save),
  }));
}

function takeView(view) {
  return {public: view.public, hand: view.hand, decision: view.decision};
}

test("D091: choose paid plowing or decline at the live round boundary", async t => {
  const browser = await connectBrowser({
    ...(chrome ? {executablePath: chrome} : {channel: "chrome"}),
    headless: true,
  });
  t.after(() => browser.close());

  for (const [key, accept, width] of [
    ["harvest", true, 390],
    ["normal", false, 1280],
    ["cpu", false, 390],
  ]) {
    await t.test(key, async () => {
      const page = await browser.newPage({viewport: {width, height: 850}, locale: "ja-JP"});
      try {
        const {save_text: saveText, space} = fixtures[key];
        await page.goto(base);
        const before = await load(page, saveText);
        assert.equal(before.decision, null);
        const tile = page.locator('#actions button[data-space="' + space + '"]');
        for (let i = 0; i < 8 && !await tile.isVisible(); i++) {
          await page.locator("#actionNav").getByRole("button", {name: "次へ", exact: true}).click();
        }
        await tile.click();
        let boundary = await afterInput(page, "/api/play", () => page.locator("#confirm").click());
        if (key !== "normal") {
          for (const phase of ["feeding", "breeding"]) {
            assert.equal(boundary.harvest.phase, phase);
            await page.getByRole("button", {name: "収穫の詳細を指定", exact: true}).click();
            boundary = await afterInput(page, "/api/harvest", () => page.locator("#confirm").click());
          }
        }
        assert.equal(boundary.public.round, key === "normal" ? 11 : 5);
        if (key === "cpu") {
          assert.equal(boundary.decision, null);
          assert.equal(boundary.public.active_player, 0);
          assert.equal(await page.getByRole("button", {name: "辞退する", exact: true}).count(), 0);
          return;
        }
        assert.equal(boundary.decision.type, "d091_plow");
        assert.equal(boundary.decision.cost, 1);
        const cell = boundary.decision.cells[0];
        assert.ok(Number.isInteger(cell), "owner has a legal cell");
        assert.match(await page.locator("#notice").textContent(), /鋤手.*食料1/);
        const selectedButton = page.getByRole("button", {
          name: accept ? "マス" + cell + "を耕す" : "辞退する",
          exact: true,
        });
        const answered = await afterInput(page, "/api/decision", () => selectedButton.click());
        assert.equal(answered.decision, null);
        assert.equal(answered.public.players[0].supply.food,
          boundary.public.players[0].supply.food - Number(accept));
        const savedAfter = (await json(await page.request.post(new URL("/api/save", base).href, {
          data: {},
        }))).save_text;
        assert.deepEqual(takeView(await load(page, savedAfter)), takeView(answered));
      } finally {
        await page.close();
      }
    });
  }
});
