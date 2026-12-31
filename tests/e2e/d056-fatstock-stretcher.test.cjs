"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  animalCount, driveUntil, filler, finishHarvest, playMinor, playOccupation, setupOccupation, saveReload, start,
} = require("./support/verify-batch20.cjs");
const {reachFeeding} = require("./support/verify-batch15.cjs");

test("D056: Fatstock Stretcher grants 1 extra food when a sheep is cooked in a cooking improvement", {
  timeout: 360000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_D056", {wood: 6}, [
    {OnPlayGainAnimal: {animal: "sheep", amount: 2}},
  ]);
  const ctx = await start(t, {
    players: 2,
    cardIds: ["D056", "E2E_SETUP_D056"],
    definitions: {E2E_SETUP_D056: setup},
  });
  const {api, errors} = ctx;
  const choose = filler([
    "lessons", "meeting_place", "major_improvement", "farm_expansion",
    "fishing", "day_laborer", "grain_seeds", "resource_market",
  ]);
  let view = await playOccupation(ctx, "E2E_SETUP_D056");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      v.hand.includes("D056") && !v.decision && !v.harvest,
    choose, 500);
  view = await playMinor(ctx, "D056");
  assert.ok(view.public.players[0].played_cards.includes("D056"));
  view = await driveUntil(api, view,
    v => v.legal.includes("major_improvement") && v.public.active_player === 0 &&
      v.public.workers_placed[0] < v.public.work_quota[0] && !v.decision && !v.harvest,
    choose, 600);
  view = await api("/api/play", {
    space: "major_improvement",
    detail: {Buy: {improvement: "fireplace2", instant_bake: 0}},
  });
  assert.ok(view.public.players[0].improvements.includes("fireplace2"));
  view = await driveUntil(api, view,
    v => v.legal.includes("farm_expansion") && v.public.active_player === 0 &&
      (v.detail_hints?.farm_expansion?.stable_cells ?? []).length > 0 &&
      !v.decision && !v.harvest,
    choose, 600);
  const stableCell = view.detail_hints.farm_expansion.stable_cells[0];
  view = await api("/api/play", {
    space: "farm_expansion",
    detail: {Build: {rooms: [], stables: [stableCell]}},
  });
  view = await reachFeeding(api, view, choose);
  const before = view.public.players[0];
  const sheepBefore = animalCount(before, "sheep");
  assert.ok(sheepBefore >= 1, "sheep are available for cooking");
  assert.ok(before.supply.food < 4, "stored food alone cannot feed the 2-person family");
  const feeding = await finishHarvest(api, view);
  const after = feeding.public.players[0];
  const cooked = sheepBefore - animalCount(after, "sheep");
  assert.ok(cooked >= 1, "a sheep was cooked during feeding");
  assert.equal(after.supply.food, before.supply.food + cooked * 2 + cooked - 4,
    "each cooked sheep yields its 2 food plus D056's 1 extra food");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("D056"));
    assert.equal(loaded.public.players[0].supply.food, after.supply.food);
  });
  assert.deepEqual(errors, []);
});
