"use strict";

const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const {test} = require("node:test");
const {gunzipSync} = require("node:zlib");
const {connectBrowser} = require("./support/browser.cjs");

// Checked-in saves keep the browser gate free of a Rust test-profile build.
// Regenerate with AGRICOLA_C016_FIXTURE_DIR=<dir> cargo test --lib c016_web_live_offer_can_decline_or_build_and_replay
// and pack normal.json/final.json into this fixture.
const fixtures = JSON.parse(gunzipSync(fs.readFileSync(path.join(__dirname, "fixtures/c016-web-saves.json.gz"))));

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
    name: "c016.json", mimeType: "application/json", buffer: Buffer.from(saveText),
  }));
}

async function save(page) {
  const response = await page.request.post(new URL("/api/save", base).href, {data: {}});
  assert.equal(response.ok(), true, await response.text());
  return (await response.json()).save_text;
}

async function play(page) {
  const reply = page.waitForResponse(response =>
    new URL(response.url()).pathname === "/api/play" && response.request().method() === "POST");
  await page.waitForFunction(() => {
    if (!document.querySelector("#editor").open) {
      const tile = document.querySelector('#actions button[data-space="meeting_place"]');
      if (!tile) {
        const next = [...document.querySelectorAll("#actionNav button")]
          .find(button => button.textContent.trim() === "次へ");
        if (!next || next.disabled) throw new Error("meeting_place is available");
        next.click();
        return false;
      }
      if (tile.disabled) return false;
      tile.click();
      return false;
    }
    const select = document.querySelector("#minor");
    if (!select || ![...select.options].some(option => option.value === "C016")) return false;
    select.value = "C016";
    select.dispatchEvent(new Event("change", {bubbles: true}));
    const confirm = document.querySelector("#confirm");
    if (!confirm || confirm.disabled) return false;
    confirm.click();
    return true;
  });
  const response = await reply;
  assert.equal(response.ok(), true, await response.text());
  const view = await response.json();
  await page.waitForFunction(() => !busy);
  return view;
}

function fences(view) { return view.public.players[0].fences.length; }
function wood(view) { return view.public.players[0].supply.wood; }

async function harvest(page, view) {
  for (const phase of ["feeding", "breeding"]) {
    assert.equal(view.harvest.phase, phase);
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
    view = await response.json();
    await page.waitForFunction(() => !busy && !document.querySelector("#editor").open);
  }
  assert.equal(view.public.round, 5);
  assert.equal(view.harvest, null);
  return view;
}

test("C016: choose or decline immediate field-adjacent fencing in Chromium", async t => {
  const browser = await connectBrowser();
  t.after(() => browser.close());
  const page = await browser.newPage({locale: "ja-JP", viewport: {width: 410, height: 760}});
  t.after(() => page.close());
  await page.goto(base);
  await page.waitForFunction(() => typeof state !== "undefined" && state !== null && !busy);

  for (const final of [false, true]) for (const accepted of [false, true]) {
    await t.test(`${final ? "final worker" : "ordinary"}: ${accepted ? "build" : "decline"}`, async () => {
      await page.evaluate(() => {
        const editor = document.querySelector("#editor");
        if (editor.open) editor.close();
      });
      const initial = await load(page, fixtures[final ? "final" : "normal"]);
      assert.equal(initial.public.players[0].farm[2].tile.Field !== undefined, true);
      const initialWood = wood(initial);
      assert.equal(initialWood, final ? 9 : 3);
      let offer = await play(page);
      assert.equal(offer.decision.type, "c016_fences");
      assert.equal(offer.decision.source_card, "C016");
      assert.equal(offer.decision.cancellable, final);
      assert.equal(offer.harvest, null);
      assert.ok(offer.decision.hints.proposals.some(p =>
        JSON.stringify(p.pastures) === "[[3]]" && p.cost_wood === 3));
      assert.match(await page.evaluate(() => document.querySelector("#notice").textContent),
        /畑の柵.*畑に接する柵は無料/);
      if (final) {
        const id = offer.decision.decision_id;
        assert.equal(await page.evaluate(() => document.querySelector("#saveGame").disabled), true);
        const blocked = await page.request.post(new URL("/api/save", base).href, {data: {}});
        assert.equal(blocked.status(), 400);
        const cancelled = await postFrom(page, "/api/decision", () =>
          clickButton(page, "この手を取り消す"));
        assert.deepEqual(cancelled.public, initial.public);
        assert.equal(cancelled.decision, null);
        offer = await play(page);
        assert.notEqual(offer.decision.decision_id, id);
      } else {
        const waiting = await save(page);
        assert.equal(await page.evaluate(() =>
          [...document.querySelectorAll("#actions button")]
            .filter(button => button.textContent.trim() === "この手を取り消す").length), 0);
        await page.reload();
        await page.waitForFunction(() => state?.decision?.type === "c016_fences" && !busy);
        const restored = await postFrom(page, "/api/load", () => page.locator("#loadGame").setInputFiles({
          name: "c016-waiting.json", mimeType: "application/json", buffer: Buffer.from(waiting),
        }));
        assert.deepEqual(restored.decision, offer.decision);
      }

      let after;
      if (accepted) {
        await clickInPage(page, "#c016FencesDecision");
        assert.equal(await page.evaluate(() => document.querySelector("#pastures").value), "");
        await clickInPage(page, "#confirm");
        await page.waitForFunction(() =>
          /牧場を選んでください/.test(document.querySelector("#editorHint").textContent));
        await clickInPage(page, "#cancel");
        assert.equal((await page.request.get(new URL("/api/state", base).href)).ok(), true);
        await page.waitForFunction(() => {
          const button = document.querySelector("#c016FencesDecision");
          if (!button) return false;
          const rect = button.getBoundingClientRect();
          return rect.width > 0 && rect.height > 0 && getComputedStyle(button).visibility !== "hidden";
        });
        await clickInPage(page, "#c016FencesDecision");
        await page.waitForFunction(() => {
          const input = document.querySelector("#pastures");
          if (!input || input.disabled) return false;
          input.value = "3";
          input.dispatchEvent(new Event("input", {bubbles: true}));
          input.dispatchEvent(new Event("change", {bubbles: true}));
          return true;
        });
        after = await postFrom(page, "/api/decision", () => clickInPage(page, "#confirm"));
      } else {
        after = await postFrom(page, "/api/decision", () => clickButton(page, "辞退する"));
      }
      assert.equal(after.decision, null);
      if (final) {
        assert.equal(after.harvest.phase, "feeding");
        assert.equal(after.harvest.preview.players[0].fences.length, accepted ? 4 : 0);
        assert.equal(after.harvest.preview.players[0].supply.wood, initialWood - (accepted ? 3 : 0));
        after = await harvest(page, after);
      }
      assert.equal(fences(after), accepted ? 4 : 0);
      assert.equal(wood(after), initialWood - (accepted ? 3 : 0));
      assert.equal(Boolean(after.public.players[0].free_field_fences_once), false);
      const saved = await save(page);
      const restored = await postFrom(page, "/api/load", () => page.locator("#loadGame").setInputFiles({
        name: "c016-finished.json", mimeType: "application/json", buffer: Buffer.from(saved),
      }));
      assert.deepEqual(restored.public, after.public);
      assert.equal(await save(page), saved);
    });
  }
});
