"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const h = require("./card-batch3-helpers.cjs");

test("C149: build a clay room for 2 food when another player renovates to stone", {timeout: 120000}, async t => {
  const {page, errors, send} = await h.openPage(t);
  const found = await h.findSeed(send, 4, ["C149"], view => view.hand.includes("C149"));
  let view = await h.resolveHarvest(send, await h.startGame(send, 4, found.cardSet, found.seed));
  const startRooms = h.roomsOf(h.player(view));
  let triggered = false;

  for (let guard = 0; guard < 220 && !triggered; guard++) {
    const owner = h.player(view);
    const supply = owner.supply;
    const available = view.available || [];
    if (h.roomsOf(owner) > startRooms) {
      triggered = true;
      break;
    }
    let action = null;
    if (!owner.played_cards.includes("C149") && available.includes("lessons")) {
      action = ["lessons", {PlayOccupation: {card_id: "C149"}}];
    } else if (owner.house === "wood") {
      if (supply.clay >= 2 && supply.reed >= 1 && available.includes("house_redevelopment")) {
        action = ["house_redevelopment", {Renovate: {bonus_improvement: null, instant_bake: 0, pastures: []}}];
      } else if (supply.clay < 2 && available.includes("clay_pit")) {
        action = ["clay_pit", "None"];
      } else if (supply.reed < 1 && available.includes("reed_bank")) {
        action = ["reed_bank", "None"];
      } else if (supply.food < 4 && available.includes("day_laborer")) {
        action = ["day_laborer", "None"];
      } else if (supply.food < 4 && available.includes("fishing")) {
        action = ["fishing", "None"];
      }
    } else if (supply.food < 2) {
      const gain = ["day_laborer", "fishing"].find(space => available.includes(space));
      if (gain) action = [gain, "None"];
    } else if (supply.food < 6) {
      const gain = ["fishing", "day_laborer"].find(space => available.includes(space));
      if (gain) action = [gain, "None"];
    }
    if (!action) {
      const fallback = ["day_laborer", "fishing", "forest", "clay_pit"]
        .find(space => available.includes(space));
      if (!fallback) break;
      action = [fallback, "None"];
    }
    view = await h.play(send, action[0], action[1]);
    if (view.decision) throw new Error(`unexpected decision: ${view.decision.type}`);
    view = await h.resolveHarvest(send, view);
    if (view.public.finished || view.public.round > 14) break;
  }

  assert.ok(triggered, "another player renovates to stone while the owner lives in a clay house");
  const owner = h.player(view);
  assert.ok(owner.played_cards.includes("C149"));
  assert.equal(owner.house, "clay");
  assert.ok(view.public.players.slice(1).some(p => p.house === "stone"));
  assert.equal(h.roomsOf(owner), startRooms + 1);
  await h.syncPage(page);
  assert.match(await page.locator("#cardBrowser").textContent(), /C149/);
  assert.deepEqual(errors, []);
});
