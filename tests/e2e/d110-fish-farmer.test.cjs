"use strict";
const assert = require("node:assert/strict");
const {test} = require("node:test");
const {connectBrowser} = require("./support/browser.cjs");
const {
  BASE, advanceUntil, apiFor, dealWithCards, finishHarvestApi, idleAction,
  owner, placeWithUi, playOccupationWithUi, reload, state,
} = require("./support/card-batch1.cjs");

const endpoint = route => new URL(route, BASE).href;
const goods = {reed_bank: "reed", clay_pit: "clay", forest: "wood"};
const spaces = Object.keys(goods);
const targetFor = pile => pile === 1 ? "reed_bank" :
  pile === 2 ? "clay_pit" : pile >= 3 ? "forest" : null;
const actor = view => (view.harvest?.preview ?? view.public).players[0];

test("D110 Fish Farmer: actual Fishing tiers, wrong-space negatives and replay", {
  timeout: 360000,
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

  // Actual registry definition, ordinary initial deal; never inject pile size,
  // resources, worker, or a played card. Inert fillers isolate the effect.
  let view = (await dealWithCards(api, {players: 2, cardIds: ["D110"]})).view;
  view = await advanceUntil(api, view, v => !v.harvest && !v.decision &&
    v.legal.includes("lessons"), v => idleAction(v, ["fishing", ...spaces]));
  await reload(page);
  view = (await playOccupationWithUi(page, "D110")).view;
  assert.ok(actor(view).played_cards.includes("D110"));
  view = await finishHarvestApi(api, view);

  const positives = new Set();
  const negatives = new Set();
  for (let step = 0; step < 35 && view.public.round <= 14; step++) {
    if (view.harvest) view = await finishHarvestApi(api, view);
    if (view.decision || !view.legal.length) break;
    const pile = view.public.accumulations.fishing ?? 0;
    const target = targetFor(pile);
    const selected = target && !positives.has(target) && view.legal.includes(target)
      ? target
      : spaces.find(s => s !== target && !negatives.has(s) && view.legal.includes(s));
    if (!selected) {
      const next = idleAction(view, ["fishing", ...spaces]) ?? idleAction(view, ["fishing"]);
      if (!next) break;
      view = await api("/api/play", {space: next[0], detail: "None"});
      continue;
    }

    const before = {...owner(view).supply};
    const material = view.public.accumulations[selected];
    assert.ok(material > 0);
    await reload(page);
    const used = await placeWithUi(page, selected);
    assert.equal(used.payload.space, selected);
    const after = actor(used.view).supply;
    const entitled = selected === target;
    assert.equal(after[goods[selected]], before[goods[selected]] + material);
    assert.equal(after.food, before.food + (entitled ? 2 : 0),
      `Fishing=${pile}, action=${selected}`);
    (entitled ? positives : negatives).add(selected);
    view = await finishHarvestApi(api, used.view);

    const raw = (await api("/api/save", {})).save_text;
    const saved = JSON.parse(raw);
    const restored = await page.request.post(endpoint("/api/load"), {
      headers: {"content-type": "application/json"}, data: raw,
    });
    assert.ok(restored.ok(), await restored.text());
    assert.deepEqual((await restored.json()).public, view.public);
    const again = JSON.parse((await api("/api/save", {})).save_text);
    assert.deepEqual(again.game.public, saved.game.public);
    assert.equal(again.game.log.integrity_hash, saved.game.log.integrity_hash);
    await reload(page);
    assert.deepEqual((await state(page)).public, view.public);
    if (positives.size === spaces.length && negatives.size === spaces.length) break;
  }
  assert.deepEqual([...positives].sort(), [...spaces].sort(),
    "all actual Fishing=1/2/3+ positive space tiers must be reached");
  assert.deepEqual([...negatives].sort(), [...spaces].sort(),
    "all three spaces must also be verified with a nonmatching tier");
  assert.deepEqual(errors, []);
});
