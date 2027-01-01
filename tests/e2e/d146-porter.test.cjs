"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {connectBrowser} = require("./support/browser.cjs");
const {
  BASE, BUILDING_SPACES, advanceUntil, apiFor, dealWithCards, finishHarvestApi,
  idleAction, owner, placeWithUi, playOccupationWithUi, reload, state,
} = require("./support/card-batch1.cjs");

const chrome = process.env.AGRICOLA_CHROME_BIN;
const goodOf = {
  forest: "wood", grove: "wood", copse: "wood",
  clay_pit: "clay", hollow: "clay", reed_bank: "reed",
  western_quarry: "stone", eastern_quarry: "stone",
};
const endpoint = route => new URL(route, BASE).href;
const actionOwner = view => (view.harvest?.preview ?? view.public).players[0];

// Real D146 registry definition, ordinary initial deal and legal actions.
// The remaining initial card slots are inert fillers as in card-batch1;
// nothing writes game state, accumulations, hand or resources mid-game.
test("D146 Porter: actual Web accumulation threshold and canonical replay", {
  timeout: 360000,
}, async t => {
  const browser = await connectBrowser({
    ...(chrome ? {executablePath: chrome} : {channel: "chrome"}),
    headless: true,
  });
  t.after(() => browser.close());

  async function exercise(qualifying) {
    const page = await browser.newPage({locale: "ja-JP", viewport: {width: 1280, height: 850}});
    const errors = [];
    page.on("pageerror", error => errors.push(error.message));
    try {
      await page.goto(BASE);
      await page.waitForFunction(() => !!state && !busy);
      const api = apiFor(page);
      let view = (await dealWithCards(api, {players: 4, cardIds: ["D146"]})).view;
      assert.ok(view.hand.includes("D146"));
      view = await advanceUntil(api, view,
        v => !v.harvest && !v.decision && v.legal.includes("lessons"),
        v => idleAction(v, BUILDING_SPACES));
      await reload(page);
      view = (await playOccupationWithUi(page, "D146")).view;
      assert.ok(actionOwner(view).played_cards.includes("D146"), "D146 actually entered play");

      // Choose by the pre-take public accumulation, never by the outcome.
      // Avoid harvesting building piles ourselves until the target is legal.
      const target = v => !v.harvest && !v.decision &&
        BUILDING_SPACES.find(space => v.legal.includes(space) &&
          (qualifying ? (v.public.accumulations[space] ?? 0) >= 4
            : v.public.accumulations[space] === 3));
      view = await advanceUntil(api, view, v => Boolean(target(v)),
        v => idleAction(v, BUILDING_SPACES) ?? idleAction(v));
      const space = target(view);
      const pile = view.public.accumulations[space];
      assert.ok(qualifying ? pile >= 4 : pile === 3);
      const good = goodOf[space];
      assert.ok(good, "target is an accumulating building material");
      const before = {...owner(view).supply};
      await reload(page);
      const used = await placeWithUi(page, space);
      assert.equal(used.payload.space, space, "real rendered action was submitted");
      const after = actionOwner(used.view).supply;
      assert.equal(after[good], before[good] + pile + Number(qualifying),
        "building pile plus exactly one D146 unit only at 4+");
      assert.equal(after.food, before.food + Number(qualifying),
        "exactly one D146 food only at 4+");

      // Read back committed state only after any staged harvest has settled.
      view = await finishHarvestApi(api, used.view);
      assert.equal(view.decision, null);
      const raw = (await api("/api/save", {})).save_text;
      const saved = JSON.parse(raw);
      assert.ok(saved.game.log.integrity_hash, "canonical save has integrity hash");
      const imported = await page.request.post(endpoint("/api/load"), {
        headers: {"content-type": "application/json"}, data: raw,
      });
      assert.ok(imported.ok(), "canonical save accepted: " + (await imported.text()).slice(0, 300));
      const restored = await imported.json();
      assert.deepEqual(restored.public, view.public);
      const savedAgain = JSON.parse((await api("/api/save", {})).save_text);
      assert.deepEqual(savedAgain.game.public, saved.game.public);
      assert.equal(savedAgain.game.log.integrity_hash, saved.game.log.integrity_hash);
      await reload(page);
      assert.deepEqual((await state(page)).public, restored.public);
      assert.deepEqual(errors, []);
    } finally {
      await page.close();
    }
  }

  await t.test("actual pile of 3: no extra material or food, save/load", () => exercise(false));
  await t.test("actual pile of 4+: one extra material and food, save/load", () => exercise(true));
});
