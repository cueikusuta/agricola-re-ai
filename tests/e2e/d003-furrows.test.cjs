"use strict";

const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const {test} = require("node:test");
const {gunzipSync} = require("node:zlib");
const {connectBrowser} = require("./support/browser.cjs");

const baseUrl = process.env.AGRICOLA_WEB_URL || "http://127.0.0.1:8787/";
const chromeBin = process.env.AGRICOLA_CHROME_BIN;
const CARD = "D003";
const EMPTY = {Field: {crop: null, remaining: 0}};
const field = (crop, remaining) => ({Field: {crop, remaining}});
// Ordinary: 3 players, two fields and both seeds, before Meeting Place.
// Last worker: 2 players, one field and one grain before the round-4 harvest.
// Both are replayable synthetic games using the setup and legal actions in
// tests/d003_furrows.rs. Keep the save strings verbatim for their 64-bit seeds.
const fixtures = JSON.parse(gunzipSync(fs.readFileSync(
  path.join(__dirname, "fixtures", "d003-web-saves.json.gz"),
)));

function workResponse(page, endpoint) {
  return page.waitForResponse(r =>
    new URL(r.url()).pathname === endpoint && r.request().method() === "POST");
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

async function confirm(page, endpoint) {
  const sent = workResponse(page, endpoint);
  await clickInPage(page, "#confirm");
  const response = await sent;
  assert.equal(response.ok(), true, await response.text());
  await page.waitForFunction(() => !document.querySelector("#editor").open);
  return response.json();
}

async function load(page, save) {
  // Wait for the initial state request after navigation before using the
  // game's single-request editor.
  await page.waitForFunction(() => state !== null && !busy);
  const sent = workResponse(page, "/api/load");
  await page.locator("#loadGame").setInputFiles({
    name: "furrows-test-save.json",
    mimeType: "application/json",
    buffer: Buffer.from(save),
  });
  const response = await sent;
  assert.equal(response.ok(), true, await response.text());
  await page.waitForFunction(() =>
    document.querySelector("#saveStatus").textContent.startsWith("読み込みました"));
  return response.json();
}

async function get(page) {
  const response = await page.request.get(new URL("/api/state", baseUrl).href);
  assert.equal(response.ok(), true);
  return response.json();
}

function post(page, route, data) {
  return page.request.post(new URL(route, baseUrl).href, {data});
}

async function localSave(page) {
  const response = await post(page, "/api/save", {});
  assert.equal(response.ok(), true, await response.text());
  return (await response.json()).save_text;
}

async function assertSaveBlockedForFurrows(page) {
  await page.waitForFunction(() =>
    document.querySelector("#saveGame").disabled && document.querySelector("#quickSave").disabled);
  const response = await post(page, "/api/save", {});
  assert.equal(response.ok(), false);
  const result = await response.json();
  assert.match(result.error, /あぜの溝.*確定してから保存/);
  assert.equal(Object.hasOwn(result, "save_text"), false);
}

function committedView(view) {
  return {board: view.public, hand: view.hand, history: view.last_actions};
}

async function openMinor(page, id = CARD) {
  await page.waitForFunction(id => {
    if (!document.querySelector("#editor").open) {
      const tile = document.querySelector('#actions button[data-space="meeting_place"]');
      if (!tile) {
        const next = [...document.querySelectorAll("#actionNav button")]
          .find(button => button.textContent.trim() === "次へ");
        if (!next || next.disabled) throw new Error("Meeting Place should be available in the fixture");
        next.click();
        return false;
      }
      if (tile.disabled) return false;
      tile.click();
      return false;
    }
    const select = document.querySelector("#minor");
    if (!select || ![...select.options].some(option => option.value === id)) return false;
    select.value = id;
    select.dispatchEvent(new Event("change", {bubbles: true}));
    return true;
  }, id);
}

async function previewWithoutCommit(page, before) {
  const sent = workResponse(page, "/api/preview");
  await clickInPage(page, "#actionPreview");
  const result = await sent;
  assert.deepEqual(await result.json(), {legal: true});
  const after = await get(page);
  assert.deepEqual(committedView(after), committedView(before));
  assert.equal(after.decision, null);
}

function assertFurrowsDecision(view, fieldAndCrop) {
  assert.equal(view.decision.type, "furrows_sow");
  assert.equal(view.decision.player, 0);
  assert.equal(view.decision.source_card, CARD);
  assert.deepEqual(view.decision.options, fieldAndCrop.map(([cell, crop]) => ({cell, crop, extra: false})));
  assert.equal(view.harvest, null);
  assert.equal(Object.hasOwn(view, "hands"), false);
}

async function chooseFurrows(page, crop, cell) {
  const {decision} = await get(page);
  let value = "decline";
  if (crop) {
    const choice = decision.options.findIndex(o => o.cell === cell && o.crop === crop && !o.extra);
    assert.notEqual(choice, -1);
    value = String(choice);
  }
  const sent = workResponse(page, "/api/decision");
  await page.waitForFunction(value => {
    if (!document.querySelector("#editor").open) {
      const trigger = document.querySelector("#furrowsDecision");
      if (!trigger || trigger.disabled) return false;
      trigger.click();
      return false;
    }
    const select = document.querySelector("#furrowsPlant");
    if (!select || ![...select.options].some(option => option.value === value)) return false;
    select.value = value;
    select.dispatchEvent(new Event("change", {bubbles: true}));
    const confirm = document.querySelector("#confirm");
    if (!confirm || confirm.disabled) return false;
    confirm.click();
    return true;
  }, value);
  const response = await sent;
  assert.equal(response.ok(), true, await response.text());
  await page.waitForFunction(() => !document.querySelector("#editor").open);
  return response.json();
}

function assertOncePassed(save) {
  const {game} = JSON.parse(save);
  // 3-player coverage distinguishes the adopted left neighbor (seat 1)
  // from the other seat. During staging the card has not reached either one.
  assert.deepEqual(game.cards.hands.map(hand => hand.includes(CARD)),
    game.config.players === 3 ? [false, true, false] : [false, true]);
  assert.equal(game.public.players.some(p => p.played_cards.includes(CARD)), false);
  assert.equal(game.log.events.filter(event =>
    event.kind === "pending_resolution" && JSON.stringify(event.payload).includes("furrows_sow")).length, 1);
}

const cropName = {grain: "小麦", vegetable: "野菜"};
test("Issue #109: D003 Web shows only legal sow choices and passes the card once", async t => {
  const browser = await connectBrowser({
    ...(chromeBin ? {executablePath: chromeBin} : {channel: "chrome"}),
    headless: true,
  });
  t.after(() => browser.close());
  let sharedPage = null;
  async function openPage() {
    if (!sharedPage) {
      sharedPage = await browser.newPage({locale: "ja-JP"});
      await sharedPage.goto(baseUrl);
    }
    return sharedPage;
  }
  t.after(() => sharedPage?.close());

  for (const [crop, cell] of [["grain", 7], ["vegetable", 6], [null, 6]]) {
    await t.test(cropName[crop] || "明示辞退", async () => {
      const page = await openPage();
      const original = await load(page, fixtures.ordinary);
      assert.equal(original.public.players.length, 3);
      await openMinor(page);
      await previewWithoutCommit(page, original);
      await clickInPage(page, "#cancel");
      assert.deepEqual(committedView(await get(page)), committedView(original));
      await openMinor(page);
      const paused = await confirm(page, "/api/play");
      assertFurrowsDecision(paused, [[6, "grain"], [6, "vegetable"], [7, "grain"], [7, "vegetable"]]);
      assert.equal(paused.hand.includes(CARD), false);
      await assertSaveBlockedForFurrows(page);

      if (crop === "grain") {
        // Reopening the page does not reset the server's pending choice.
        // Complete the choice before saving and loading, as with other
        // interactive decisions in the existing Web save format.
        const intermediate = await get(page);
        await page.reload();
        await assertSaveBlockedForFurrows(page);
        assert.deepEqual(await get(page), intermediate);
        const token = paused.decision.decision_id;
        for (const data of [
          {decision_id: token + 1, planting: null},
          {decision_id: token, planting: {cell: 0, crop: "grain"}},
          {decision_id: token, planting: [{cell: 6, crop: "grain"}, {cell: 7, crop: "grain"}]},
        ]) {
          assert.equal((await post(page, "/api/decision", data)).ok(), false);
        }
        await page.waitForFunction(() => {
          if (!document.querySelector("#editor").open) {
            const trigger = document.querySelector("#furrowsDecision");
            if (!trigger || trigger.disabled) return false;
            trigger.click();
            return false;
          }
          return true;
        });
        await clickInPage(page, "#confirm"); // No implicit choice or decline.
        await page.waitForFunction(() =>
          document.querySelector("#editorHint").textContent.includes("選ぶか、辞退"));
        assert.match(await page.evaluate(() =>
          document.querySelector("#editorHint").textContent), /選ぶか、辞退/);
        await page.keyboard.press("Escape");
        assert.deepEqual(await get(page), intermediate);
      }

      const after = await chooseFurrows(page, crop, cell);
      const other = cell === 6 ? 7 : 6;
      assert.equal(after.decision, null);
      assert.deepEqual(await page.evaluate(() =>
        ["#saveGame", "#quickSave"].map(selector => document.querySelector(selector).disabled)), [false, false]);
      assert.deepEqual(after.public.players[0].farm[cell].tile, crop ? field(crop, crop === "grain" ? 3 : 2) : EMPTY);
      assert.deepEqual(after.public.players[0].farm[other].tile, EMPTY);
      for (const good of ["grain", "vegetable"]) {
        assert.equal(after.public.players[0].supply[good], original.public.players[0].supply[good] - Number(crop === good));
      }
      const save = await localSave(page);
      assertOncePassed(save);
      assert.equal((await post(page, "/api/decision", {decision_id: paused.decision.decision_id, planting: null})).ok(), false);
      assert.deepEqual(await localSave(page), save);

      // Save using the ordinary browser download, then read back its exact
      // contents through the existing load UI.
      const download = page.waitForEvent("download");
      await page.locator("#saveGame").click();
      const stream = await (await download).createReadStream();
      const chunks = [];
      for await (const chunk of stream) chunks.push(chunk);
      const downloaded = Buffer.concat(chunks).toString("utf8");
      assert.equal(downloaded, save);
      const reloaded = await load(page, downloaded);
      assert.deepEqual(committedView(reloaded), committedView(after));
    });
  }

  for (const crop of ["grain", null]) {
    await t.test("最終ワーカーで収穫前に " + (crop ? "小麦をまく" : "辞退する"), async () => {
      const page = await openPage();
      const original = await load(page, fixtures.lastWorker);
      assert.equal(original.public.round, 4);
      await openMinor(page);
      await previewWithoutCommit(page, original);
      const paused = await confirm(page, "/api/play");
      assertFurrowsDecision(paused, [[6, "grain"]]);
      assert.deepEqual(committedView(paused), committedView(original));
      await assertSaveBlockedForFurrows(page);
      assert.equal((await post(page, "/api/harvest", {feeding: {}})).ok(), false);
      assert.equal((await post(page, "/api/decision", {decision_id: paused.decision.decision_id, planting: {cell: 0, crop: "grain"}})).ok(), false);
      await page.waitForFunction(() => {
        if (!document.querySelector("#editor").open) {
          const trigger = document.querySelector("#furrowsDecision");
          if (!trigger || trigger.disabled) return false;
          trigger.click();
          return false;
        }
        const cancel = document.querySelector("#cancel");
        if (!cancel || cancel.disabled) return false;
        cancel.click();
        return true;
      });
      await page.reload();
      assert.deepEqual(await get(page), paused);

      const feeding = await chooseFurrows(page, crop, 6);
      const expectedTile = crop ? field(crop, 2) : EMPTY;
      assert.deepEqual(committedView(feeding), committedView(original));
      assert.equal(feeding.harvest.phase, "feeding");
      assert.deepEqual(feeding.harvest.preview.players[0].farm[6].tile, expectedTile);
      assert.equal((await post(page, "/api/decision", {decision_id: paused.decision.decision_id, planting: null})).ok(), false);
      assert.deepEqual(await get(page), feeding);

      const openHarvest = () => clickButton(page, "収穫の詳細を指定");
      await openHarvest();
      const bred = await confirm(page, "/api/harvest");
      assert.deepEqual(committedView(bred), committedView(original));
      assert.equal(bred.harvest.phase, "breeding");
      assert.deepEqual(bred.harvest.preview.players[0].farm[6].tile, expectedTile);
      await openHarvest();
      await page.keyboard.press("Escape");
      assert.deepEqual(await get(page), bred);
      await openHarvest();
      const finished = await confirm(page, "/api/harvest");
      assert.equal(finished.public.round, 5);
      assert.equal(finished.harvest, null);
      assert.deepEqual(await page.evaluate(() =>
        ["#saveGame", "#quickSave"].map(selector => document.querySelector(selector).disabled)), [false, false]);
      assert.deepEqual(finished.public.players[0].farm[6].tile, expectedTile);
      const save = await localSave(page);
      assertOncePassed(save);
      assert.equal((await post(page, "/api/harvest", {breeding: {}})).ok(), false);
      assert.equal((await post(page, "/api/decision", {decision_id: paused.decision.decision_id, planting: null})).ok(), false);
      assert.deepEqual(await localSave(page), save);
      assert.deepEqual(committedView(await load(page, save)), committedView(finished));
    });
  }

  await t.test("別の小進歩は従来どおり選択なしで確定", async () => {
    const page = await openPage();
    await load(page, fixtures.ordinary);
    await openMinor(page, "B038");
    const after = await confirm(page, "/api/play");
    assert.equal(after.decision, null);
    assert.ok(after.public.players[0].played_cards.includes("B038"));
    assert.ok(after.hand.includes(CARD));
    assert.equal(await page.evaluate(() => document.querySelector("#saveGame").disabled), false);
    const save = await localSave(page);
    assert.deepEqual(committedView(await load(page, save)), committedView(after));
  });
});
