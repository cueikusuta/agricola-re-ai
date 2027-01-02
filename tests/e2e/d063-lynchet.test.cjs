"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, filler, finishHarvest, isField, playMinor, playOccupation, setupOccupation, saveReload, start,
} = require("./support/verify-batch20.cjs");

const ADJACENT_TO_HOUSE = [1, 6, 10];

test("D063: Lynchet gains 1 food per harvested field orthogonally adjacent to the house", {
  timeout: 300000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_D063", {food: 24, grain: 2}, [
    {OnPlayPlowField: {fields: 2, adjacent: false, vegetable_only: false}},
    {OnPlaySowCrop: {crop: "grain", max_fields: 2}},
  ]);
  const ctx = await start(t, {
    players: 2,
    cardIds: ["D063", "E2E_SETUP_D063"],
    definitions: {E2E_SETUP_D063: setup},
  });
  const {api, errors} = ctx;
  const choose = filler(["lessons", "meeting_place", "fishing", "day_laborer", "resource_market"]);
  let view = await playOccupation(ctx, "E2E_SETUP_D063");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      v.hand.includes("D063") && !v.decision,
    choose, 300);
  view = await playMinor(ctx, "D063");
  assert.ok(view.public.players[0].played_cards.includes("D063"));
  let current = view;
  for (let step = 0; step < 800 && current.public.round < 9; step++) {
    if (current.harvest) { current = await finishHarvest(api, current); continue; }
    assert.equal(current.decision ?? null, null, "no decision interrupts the setup rounds");
    assert.equal(current.public.finished, false, "the game does not finish before round 9");
    const action = choose(current);
    assert.ok(action, `no filler action at round ${current.public.round}`);
    current = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
  }
  assert.equal(current.public.round, 9, "the round-9 harvest carries grain fields with one crop left");
  const owner = current.public.players[0];
  const adjacentHarvested = ADJACENT_TO_HOUSE.filter(i =>
    isField(owner.farm[i]) && owner.farm[i].tile.Field.crop === "grain" &&
    owner.farm[i].tile.Field.remaining === 1).length;
  assert.ok(adjacentHarvested >= 1, "at least one harvested grain field is adjacent to the house");
  let prevFood = null;
  for (let step = 0; step < 200 && !current.harvest; step++) {
    assert.equal(current.decision ?? null, null, "no decision before the round-9 harvest");
    prevFood = current.public.players[0].supply.food;
    const action = choose(current);
    assert.ok(action, `no filler action at round ${current.public.round}`);
    current = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
  }
  assert.ok(current.harvest, "the round-9 harvest begins");
  view = await finishHarvest(api, current);
  assert.equal(view.public.round, 10);
  assert.equal(view.public.players[0].supply.food, prevFood + adjacentHarvested - 4,
    `Lynchet grants ${adjacentHarvested} food before feeding pays 4 food`);
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("D063"));
    assert.equal(loaded.public.players[0].supply.food, view.public.players[0].supply.food);
  });
  assert.deepEqual(errors, []);
});
