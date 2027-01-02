"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const h = require("./card-batch3-helpers.cjs");

test("C132: place wood on stone rooms when renovating to a stone house in the browser", {timeout: 90000}, async t => {
  const {page, errors, send} = await h.openPage(t);
  const found = await h.findSeed(send, 3, ["C132"], view => view.hand.includes("C132"));
  let view = await h.resolveHarvest(send, await h.startGame(send, 3, found.cardSet, found.seed));

  for (let guard = 0; guard < 80; guard++) {
    const owner = h.player(view);
    const supply = owner.supply;
    const available = view.available || [];
    if (owner.house === "clay" && supply.stone >= 2 && supply.reed >= 1
        && supply.wood >= 2 && available.includes("house_redevelopment")) break;
    let action = null;
    if (owner.house === "wood") {
      if (supply.clay >= 2 && supply.reed >= 1 && available.includes("house_redevelopment")) {
        action = ["house_redevelopment", {Renovate: {bonus_improvement: null, instant_bake: 0, pastures: []}}];
      } else if (supply.clay < 2 && available.includes("clay_pit")) {
        action = ["clay_pit", "None"];
      } else if (supply.reed < 1 && available.includes("reed_bank")) {
        action = ["reed_bank", "None"];
      } else if (supply.stone < 2 && available.includes("resource_market")) {
        action = ["resource_market", {MarketChoice: "stone"}];
      } else if (supply.wood < 3 && available.includes("forest")) {
        action = ["forest", "None"];
      }
    } else {
      if (supply.stone < 2 && available.includes("resource_market")) {
        action = ["resource_market", {MarketChoice: "stone"}];
      } else if (supply.reed < 1 && available.includes("reed_bank")) {
        action = ["reed_bank", "None"];
      } else if (supply.wood < 2 && available.includes("forest")) {
        action = ["forest", "None"];
      }
    }
    if (!action && !owner.played_cards.includes("C132") && available.includes("lessons")) {
      action = ["lessons", {PlayOccupation: {card_id: "C132"}}];
    }
    if (!action) {
      const fallback = ["day_laborer", "fishing", "forest", "clay_pit", "meeting_place"]
        .find(space => available.includes(space));
      assert.ok(fallback, `no legal action at round ${view.public.round}`);
      action = [fallback, "None"];
    }
    view = await h.play(send, action[0], action[1]);
    if (view.decision) throw new Error(`unexpected decision: ${view.decision.type}`);
    view = await h.resolveHarvest(send, view);
  }

  const before = h.player(view);
  assert.equal(before.house, "clay");
  const woodBefore = before.supply.wood;
  await h.syncPage(page);

  const renovate = await h.uiPlay(page, "house_redevelopment");
  const owner = h.player(renovate.view);
  assert.equal(owner.house, "stone");
  const roomCells = owner.farm
    .map((cell, index) => (cell.tile === "Room" ? index : -1))
    .filter(index => index >= 0);
  assert.ok(roomCells.length >= 2);
  assert.ok(roomCells.every(index => owner.farm[index].wood_on_room === 1),
    "C132 places 1 wood on every room");
  assert.equal(owner.supply.wood, woodBefore - roomCells.length);
  assert.ok(owner.played_cards.includes("C132"));
  assert.deepEqual(errors, []);
});
