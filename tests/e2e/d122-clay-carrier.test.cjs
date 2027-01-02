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
const FOOD_SPACES = ["day_laborer", "fishing", "traveling_players"];
const exchangeIndex = view => (view.free_action_hints?.exchanges ?? [])
  .findIndex(action => action.CardAnytime?.card_id === id);
const actor = view => (view.harvest?.preview ?? view.public).players[0];
const roundUses = view => (view.harvest?.preview ?? view.public).card_uses?.[id] ?? 0;

test("D122 Clay Carrier: on-play clay, voluntary own-turn purchase once per round, rejections, save/replay", {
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
  view = await advanceUntil(
    api,
    view,
    v => !v.harvest && !v.decision && v.legal.includes("lessons"),
    v => idleAction(v, FOOD_SPACES) ?? idleAction(v),
  );

  async function canonical() {
    const raw = (await api("/api/save", {})).save_text;
    const saved = JSON.parse(raw);
    assert.ok(saved.game.log.integrity_hash, "saved log carries an integrity hash");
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

  async function rejectFree(action, saved, message) {
    const refused = await page.request.post(url("/api/free"), {data: {action}});
    assert.equal(refused.status(), 400, message);
    assert.equal((await api("/api/save", {})).save_text, saved, message);
  }

  async function buy() {
    const index = exchangeIndex(view);
    assert.ok(index >= 0, "the D122 purchase is offered");
    const action = view.free_action_hints.exchanges[index];
    assert.equal(action.CardAnytime.card_id, id);
    const before = {...owner(view).supply};
    const beforePoints = owner(view).bonus_points;
    const workers = [...view.public.workers_placed];
    const round = view.public.round;
    await reload(page);
    await page.locator("#free").click();
    await page.locator("#freeKind").selectOption("exchange:" + index);
    const detail = await page.locator("#freeExchangeDetail").textContent();
    assert.match(detail, /D122/);
    assert.match(detail, /食料2 → 粘土2/);
    assert.doesNotMatch(detail, /ボーナス/);
    // Cancellation is voluntary and does not spend resources or the round use.
    const raw = (await api("/api/save", {})).save_text;
    await page.locator("#cancel").click();
    assert.equal((await api("/api/save", {})).save_text, raw);
    await page.locator("#free").click();
    await page.locator("#freeKind").selectOption("exchange:" + index);
    const result = await uiPost(page, "/api/free", () => page.locator("#confirm").click());
    assert.deepEqual(result.payload.action, action);
    view = result.view;
    assert.equal(view.public.round, round);
    assert.equal(owner(view).supply.food, before.food - 2);
    assert.equal(owner(view).supply.clay, before.clay + 2);
    assert.equal(owner(view).bonus_points, beforePoints);
    assert.deepEqual(view.public.workers_placed, workers);
    assert.equal(roundUses(view), 1);
    assert.equal(exchangeIndex(view), -1);
    const saved = await canonical();
    await rejectFree(action, saved, "same-round second purchase must be atomically rejected");
    return action;
  }

  const preClay = owner(view).supply.clay;
  const preFood = owner(view).supply.food;
  const prePoints = owner(view).bonus_points;
  const playRound = view.public.round;
  assert.equal(exchangeIndex(view), -1);
  const prePlaySaved = await canonical();
  await rejectFree(
    {CardAnytime: {card_id: id, effect_index: 1, payload: {quantity: 1}}},
    prePlaySaved,
    "purchase before playing D122 must be atomically rejected",
  );

  await reload(page);
  view = (await playOccupationWithUi(page, id)).view;
  assert.ok(actor(view).played_cards.includes(id));
  assert.equal(actor(view).supply.clay, preClay + 2);
  assert.equal(actor(view).supply.food, preFood);
  assert.equal(actor(view).bonus_points, prePoints);
  assert.equal(roundUses(view), 0, "on-play clay must not consume the round purchase");
  view = await finishHarvestApi(api, view);

  if (view.public.round === playRound && !view.harvest && !view.decision && owner(view).supply.food >= 2) {
    assert.ok(exchangeIndex(view) >= 0, "D122 purchase is offered in the same round it enters play");
  }

  // Natural early-round shortage check: buy with starting 2/3 food so 0/1 food
  // remains when the next round clears card_uses (before the first harvest).
  let shortageChecked = false;
  if (
    view.public.round <= 3 &&
    !view.harvest &&
    !view.decision &&
    owner(view).supply.food >= 2 &&
    owner(view).supply.food < 4
  ) {
    const shortageBuyRound = view.public.round;
    const canonicalAction = await buy();
    assert.ok(owner(view).supply.food < 2);
    view = await advanceUntil(
      api,
      view,
      v => !v.harvest && !v.decision && v.public.round === shortageBuyRound + 1,
      v => idleAction(v, FOOD_SPACES),
    );
    assert.equal(view.public.round, shortageBuyRound + 1);
    assert.equal(roundUses(view), 0, "next round clears D122 card_uses");
    assert.ok(owner(view).supply.food < 2);
    assert.equal(exchangeIndex(view), -1, "D122 is not offered when food < 2");
    const shortageSaved = await canonical();
    await rejectFree(canonicalAction, shortageSaved, "insufficient food must be atomically rejected");
    shortageChecked = true;
  }
  assert.ok(shortageChecked, "early-round food shortage check must execute");

  // Accumulate food with ordinary spaces; require enough for two purchases so
  // absence after the first cannot be explained by insufficient payment.
  const seek = (minRound, minFood = 4) => advanceUntil(
    api,
    view,
    v => !v.harvest && !v.decision && v.public.round >= minRound &&
      owner(v).supply.food >= minFood && exchangeIndex(v) >= 0,
    v => idleAction(v, ["grain_seeds", "forest", "clay_pit", "reed_bank"]) ?? idleAction(v),
  );
  view = await seek(view.public.round, 4);
  const fullRound = view.public.round;
  const batchSaved = await canonical();
  const batchAction = {
    CardAnytime: {
      card_id: id,
      effect_index: view.free_action_hints.exchanges[exchangeIndex(view)].CardAnytime.effect_index,
      payload: {quantity: 2},
    },
  };
  await rejectFree(batchAction, batchSaved, "batch quantity must be atomically rejected");
  await buy();

  // Verify next-round reset and reuse directly on fullRound + 1 (gathering food
  // only if an intervening harvest reduced food below 2).
  view = await advanceUntil(
    api,
    view,
    v => !v.harvest && !v.decision && v.public.round === fullRound + 1,
    v => idleAction(v, ["grain_seeds", "forest", "clay_pit", "reed_bank"]) ?? idleAction(v),
  );
  assert.equal(view.public.round, fullRound + 1);
  assert.equal(roundUses(view), 0, "next round clears D122 card_uses");
  if (owner(view).supply.food < 2) {
    assert.equal(exchangeIndex(view), -1);
    view = await seek(fullRound + 1, 2);
  }
  assert.ok(view.public.round >= fullRound + 1);
  await buy();
  assert.deepEqual(errors, []);
});
