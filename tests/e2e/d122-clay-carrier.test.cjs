"use strict";
const assert = require("node:assert/strict");
const {test} = require("node:test");
const {connectBrowser} = require("./support/browser.cjs");
const {
  BASE, advanceUntil, apiFor, dealWithCards, finishHarvestApi, idleAction,
  owner, playOccupationWithUi, reload, state, uiPost,
} = require("./support/card-batch1.cjs");
const url = route => new URL(route, BASE).href;
const id = "D122";
const exchangeIndex = view => (view.free_action_hints?.exchanges ?? [])
  .findIndex(action => action.CardAnytime?.card_id === id);
const actor = view => (view.harvest?.preview ?? view.public).players[0];

test("D122 Clay Carrier: on-play clay, voluntary own-turn purchase once per round, save/replay", {
  timeout: 240000,
}, async t => {
  const chrome = process.env.AGRICOLA_CHROME_BIN;
  const browser = await connectBrowser({
    ...(chrome ? {executablePath: chrome} : {channel: "chrome"}), headless: true,
  });
  t.after(() => browser.close());
  const page = await browser.newPage({locale: "ja-JP", viewport: {width: 1280, height: 850}});
  const errors = [];
  page.on("pageerror", error => errors.push(error.message));
  await page.goto(BASE);
  await page.waitForFunction(() => !!state && !busy);
  const api = apiFor(page);
  let view = (await dealWithCards(api, {players: 2, cardIds: [id]})).view;
  view = await advanceUntil(api, view, v => !v.harvest && !v.decision &&
    v.legal.includes("lessons"), v => idleAction(v));
  const preClay = owner(view).supply.clay;
  assert.equal(exchangeIndex(view), -1);
  await reload(page);
  view = (await playOccupationWithUi(page, id)).view;
  assert.ok(actor(view).played_cards.includes(id));
  assert.equal(actor(view).supply.clay, preClay + 2);
  view = await finishHarvestApi(api, view);

  async function canonical() {
    const raw = (await api("/api/save", {})).save_text;
    const saved = JSON.parse(raw);
    const response = await page.request.post(url("/api/load"), {
      headers: {"content-type": "application/json"}, data: raw,
    });
    assert.ok(response.ok(), await response.text());
    assert.deepEqual((await response.json()).public, view.public);
    const again = JSON.parse((await api("/api/save", {})).save_text);
    assert.deepEqual(again.game.public, saved.game.public);
    assert.equal(again.game.log.integrity_hash, saved.game.log.integrity_hash);
    await reload(page);
    assert.deepEqual((await state(page)).public, view.public);
    return raw;
  }

  async function buy() {
    const index = exchangeIndex(view);
    assert.ok(index >= 0, "the D122 purchase is offered");
    const action = view.free_action_hints.exchanges[index];
    const before = {...owner(view).supply};
    const workers = view.public.workers_placed;
    await reload(page);
    await page.locator("#free").click();
    await page.locator("#freeKind").selectOption("exchange:" + index);
    // Cancellation is voluntary and does not spend resources or the round use.
    const raw = (await api("/api/save", {})).save_text;
    await page.locator("#cancel").click();
    assert.equal((await api("/api/save", {})).save_text, raw);
    await page.locator("#free").click();
    await page.locator("#freeKind").selectOption("exchange:" + index);
    const result = await uiPost(page, "/api/free", () => page.locator("#confirm").click());
    assert.deepEqual(result.payload.action, action);
    view = result.view;
    assert.equal(owner(view).supply.food, before.food - 2);
    assert.equal(owner(view).supply.clay, before.clay + 2);
    assert.deepEqual(view.public.workers_placed, workers);
    assert.equal(exchangeIndex(view), -1);
    const saved = await canonical();
    const refused = await page.request.post(url("/api/free"), {data: {action}});
    assert.ok(!refused.ok(), "same-round second purchase must be atomically rejected");
    assert.equal((await api("/api/save", {})).save_text, saved);
  }

  // Accumulate food with ordinary spaces; require enough for two purchases so
  // absence after the first cannot be explained by insufficient payment.
  const seek = minRound => advanceUntil(api, view,
    v => !v.harvest && !v.decision && v.public.round >= minRound &&
      owner(v).supply.food >= 4 && exchangeIndex(v) >= 0,
    v => idleAction(v, ["grain_seeds", "forest", "clay_pit", "reed_bank"]) ?? idleAction(v));
  view = await seek(view.public.round);
  const firstRound = view.public.round;
  await buy();
  view = await seek(firstRound + 1);
  assert.ok(view.public.round > firstRound);
  await buy();
  assert.deepEqual(errors, []);
});
