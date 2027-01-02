"use strict";

const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const {test} = require("node:test");
const {gunzipSync} = require("node:zlib");
const {connectBrowser} = require("./support/browser.cjs");

// Checked-in saves keep the browser gate free of a Rust test-profile build.
// Regenerate with AGRICOLA_C015_FIXTURE_DIR=<dir> cargo test --lib c015_write_browser_fixtures
// and pack normal.json/final.json into this fixture.
const fixtures = JSON.parse(gunzipSync(fs.readFileSync(path.join(__dirname, "fixtures/c015-web-saves.json.gz"))));

const base = process.env.AGRICOLA_WEB_URL || "http://127.0.0.1:8787/";
const chrome = process.env.AGRICOLA_CHROME_BIN;

async function postFrom(page, route, action) {
  const waiting = page.waitForResponse(response =>
    new URL(response.url()).pathname === route && response.request().method() === "POST");
  await action();
  const response = await waiting;
  assert.equal(response.ok(), true, await response.text());
  const view = await response.json();
  await page.waitForFunction(() => !busy);
  return view;
}

async function clickInPage(page, selector) {
  await page.waitForFunction(selector => {
    const element = document.querySelector(selector);
    if (!element || element.disabled) return false;
    element.click();
    return true;
  }, selector);
}

async function clickButton(page, label) {
  await page.waitForFunction(label => {
    const button = [...document.querySelectorAll("#actions button")]
      .find(button => button.textContent.trim() === label);
    if (!button || button.disabled) return false;
    button.click();
    return true;
  }, label);
}

function load(page, saveText) {
  return postFrom(page, "/api/load", () => page.locator("#loadGame").setInputFiles({
    name: "c015.json", mimeType: "application/json", buffer: Buffer.from(saveText),
  }));
}

async function save(page) {
  const response = await page.request.post(new URL("/api/save", base).href, {data: {}});
  assert.equal(response.ok(), true, await response.text());
  return (await response.json()).save_text;
}

async function play(page, amount) {
  const reply = page.waitForResponse(response =>
    new URL(response.url()).pathname === "/api/play" && response.request().method() === "POST");
  await page.waitForFunction(amount => {
    if (!document.querySelector("#editor").open) {
      const tile = document.querySelector('#actions button[data-space="pig_market"]');
      if (!tile) {
        const next = [...document.querySelectorAll("#actionNav button")]
          .find(button => button.textContent.trim() === "次へ");
        if (!next || next.disabled) throw new Error("pig_market is available");
        next.click();
        return false;
      }
      if (tile.disabled) return false;
      tile.click();
      return false;
    }
    const pet = document.querySelector("#pet");
    const discard = document.querySelector("#discard");
    const confirm = document.querySelector("#confirm");
    if (!pet || !discard || !confirm || confirm.disabled) return false;
    pet.checked = true;
    pet.dispatchEvent(new Event("input", {bubbles: true}));
    pet.dispatchEvent(new Event("change", {bubbles: true}));
    discard.value = String(amount - 1);
    discard.dispatchEvent(new Event("input", {bubbles: true}));
    discard.dispatchEvent(new Event("change", {bubbles: true}));
    confirm.click();
    return true;
  }, amount);
  const response = await reply;
  assert.equal(response.ok(), true, await response.text());
  const view = await response.json();
  await page.waitForFunction(() => !busy);
  return view;
}

async function buildPasture(page) {
  await clickInPage(page, "#c015FencesDecision");
  await page.waitForFunction(() => {
    const input = document.querySelector("#pastures");
    if (!input || input.disabled) return false;
    input.value = "1";
    input.dispatchEvent(new Event("input", {bubbles: true}));
    input.dispatchEvent(new Event("change", {bubbles: true}));
    return true;
  });
  return postFrom(page, "/api/decision", () => clickInPage(page, "#confirm"));
}

test("C015: build and select the new pasture in Chromium", async t => {
  const browser = await connectBrowser();
  t.after(() => browser.close());
  const page = await browser.newPage({locale: "ja-JP"});
  t.after(() => page.close());
  await page.goto(base);
  await page.waitForFunction(() => state !== null && !busy);
  for (const final of [false, true]) {
    await t.test(final ? "final worker" : "ordinary worker", async () => {
      await page.evaluate(() => {
        const editor = document.querySelector("#editor");
        if (editor.open) editor.close();
        delete window.__c015PlacementClicked;
        delete window.__c015CellClicked;
      });
      const initial = await load(page, fixtures[final ? "final" : "normal"]);
      const woodValue = initial.public.players[0].supply.wood;
      const amount = initial.public.animal_accumulations.pig_market;
      const offer = await play(page, amount);
      assert.equal(offer.decision.type, "c015_fences");
      const child = await buildPasture(page);
      assert.equal(child.decision.type, "c015_market_placement");
      assert.notEqual(child.decision.decision_id, offer.decision.decision_id);
      assert.deepEqual(child.decision.player_projection.pastures[0].cells, [1]);
      assert.equal(child.decision.player_projection.supply.wood, woodValue - 4);
      if (final) {
        assert.deepEqual(child.public, initial.public);
        const canceled = await postFrom(page, "/api/decision", () =>
          clickButton(page, "この手を取り消す"));
        assert.deepEqual(canceled.public, initial.public);
        await play(page, amount);
        await buildPasture(page);
      } else {
        const waiting = await save(page);
        const restored = await postFrom(page, "/api/load", () => page.locator("#loadGame").setInputFiles({
          name: "c015-waiting.json", mimeType: "application/json", buffer: Buffer.from(waiting),
        }));
        assert.deepEqual(restored.decision, child.decision);
      }
      const animalPastures = await page.waitForFunction(() => {
        if (!window.__c015PlacementClicked) {
          const button = document.querySelector("#c015MarketPlacement");
          if (!button || button.disabled) return false;
          button.click();
          window.__c015PlacementClicked = true;
          return false;
        }
        if (!window.__c015CellClicked) {
          const cell = document.querySelector('#farmPicker [data-cell="1"]');
          if (!cell || cell.disabled) return false;
          cell.click();
          window.__c015CellClicked = true;
          return false;
        }
        const input = document.querySelector("#animalPastures");
        return input ? input.value : false;
      });
      assert.equal(await animalPastures.jsonValue(), "0:1");
      await page.waitForFunction(amount => {
        const input = document.querySelector("#discard");
        if (!input || input.disabled) return false;
        input.value = String(amount);
        input.dispatchEvent(new Event("input", {bubbles: true}));
        input.dispatchEvent(new Event("change", {bubbles: true}));
        return true;
      }, child.decision.amount - 1);
      let after = await postFrom(page, "/api/decision", () => clickInPage(page, "#confirm"));
      if (final) {
        assert.equal(after.harvest.phase, "feeding");
        assert.equal(after.harvest.preview.players[0].pastures[0].animal, "boar");
        for (const phase of ["feeding", "breeding"]) {
          assert.equal(after.harvest.phase, phase);
          const reply = page.waitForResponse(response =>
            new URL(response.url()).pathname === "/api/harvest" && response.request().method() === "POST");
          await page.waitForFunction(() => {
            if (!document.querySelector("#editor").open) {
              const button = [...document.querySelectorAll("#actions button")]
                .find(button => button.textContent.trim() === "収穫の詳細を指定");
              if (!button || button.disabled) return false;
              button.click();
              return false;
            }
            const confirm = document.querySelector("#confirm");
            if (!confirm || confirm.disabled) return false;
            confirm.click();
            return true;
          });
          const response = await reply;
          assert.equal(response.ok(), true, await response.text());
          after = await response.json();
          await page.waitForFunction(() => !busy && !document.querySelector("#editor").open);
        }
      }
      assert.equal(after.public.players[0].pastures[0].animal, "boar");
      assert.equal(after.public.players[0].supply.wood, woodValue - 4);
      const saved = await save(page);
      const restored = await postFrom(page, "/api/load", () => page.locator("#loadGame").setInputFiles({
        name: "c015-finished.json", mimeType: "application/json", buffer: Buffer.from(saved),
      }));
      assert.deepEqual(restored.public, after.public);
    });
  }
});
