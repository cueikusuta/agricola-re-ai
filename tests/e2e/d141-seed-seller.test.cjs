"use strict";
const assert = require("node:assert/strict");
const {test} = require("node:test");
const {connectBrowser} = require("./support/browser.cjs");
const {
  BASE, advanceUntil, apiFor, dealWithCards, finishHarvestApi, idleAction,
  owner, placeWithUi, playOccupationWithUi, reload, state,
} = require("./support/card-batch1.cjs");
const id = "D141";
const url = route => new URL(route, BASE).href;
const actor = view => (view.harvest?.preview ?? view.public).players[0];

test("D141 Seed Seller: real occupation play, repeat Grain Seeds only, canonical replay", {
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
  let view = (await dealWithCards(api, {players: 3, cardIds: [id]})).view;

  async function work(space, expectedGain) {
    const before = owner(view).supply.grain;
    await reload(page);
    const result = await placeWithUi(page, space);
    assert.equal(result.payload.space, space);
    assert.equal(actor(result.view).supply.grain, before + expectedGain);
    view = await finishHarvestApi(api, result.view);
  }

  async function reach(space, minimumRound = 1) {
    view = await advanceUntil(api, view, v => !v.harvest && !v.decision &&
      v.public.round >= minimumRound && v.legal.includes(space),
      v => idleAction(v, ["grain_seeds"]) ?? idleAction(v));
  }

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
  }

  // Before the occupation, the ordinary board space pays exactly one grain.
  await reach("grain_seeds");
  assert.ok(!owner(view).played_cards.includes(id));
  await work("grain_seeds", 1);
  await reach("lessons");
  const before = owner(view).supply.grain;
  await reload(page);
  view = (await playOccupationWithUi(page, id)).view;
  assert.ok(actor(view).played_cards.includes(id));
  assert.equal(actor(view).supply.grain, before + 1);
  view = await finishHarvestApi(api, view);
  await canonical();

  await reach("grain_seeds");
  const firstRound = view.public.round;
  await work("grain_seeds", 2);
  await reach("day_laborer");
  await work("day_laborer", 0);
  await reach("grain_seeds", firstRound + 1);
  await work("grain_seeds", 2);
  await canonical();
  assert.deepEqual(errors, []);
});
