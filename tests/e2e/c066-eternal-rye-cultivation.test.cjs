"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, playMinor, playOccupation, safe, saveReload, setupOccupation, start,
} = require("./support/verify-batch12.cjs");

const HARVEST_ROUNDS = [4, 7, 9, 11, 13, 14];

test("C066: Eternal Rye Cultivation grants 1 food after harvest with exactly 2 grain", {
  timeout: 300000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C066", {food: 20, wood: 5, grain: 2});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C066", "E2E_SETUP_C066"],
    definitions: {E2E_SETUP_C066: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C066");

  view = await driveUntil(api, view,
    v => v.legal.includes("farmland") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, safe, 400);
  const cell = view.detail_hints.farmland.plow_cells[0];
  view = await api("/api/play", {space: "farmland", detail: {Plow: {cell}}});

  view = await driveUntil(api, view,
    v => v.legal.includes("grain_utilization") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, safe, 400);
  view = await api("/api/play", {
    space: "grain_utilization",
    detail: {SowDetailed: {plantings: [{cell, crop: "grain", extra: false}], baking: []}},
  });
  assert.ok(view.public.players[0].farm.some(c =>
    c.tile && typeof c.tile === "object" && c.tile.Field && c.tile.Field.crop === "grain"),
  "a grain field is planted");

  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, safe, 400);
  view = await playMinor(ctx, "C066");
  assert.ok(view.public.players[0].played_cards.includes("C066"));

  let harvestChecked = false;
  let tuned = false;
  for (let step = 0; step < 400 && !harvestChecked; step++) {
    assert.equal(view.decision, null, "no decision interrupts the setup");
    if (view.public.finished) break;
    if (view.harvest) {
      if (view.harvest.phase === "feeding") {
        const preview = view.harvest.preview?.players?.[0] ?? view.public.players[0];
        const grainAtFeeding = preview.supply.grain;
        const foodAtFeeding = preview.supply.food;
        const feedingCost = (preview.family ?? 2) * 2;
        const current = await finishHarvest(api, view);
        const after = current.public.players[0].supply;
        if (grainAtFeeding === 2) {
          assert.equal(after.food, foodAtFeeding - feedingCost + 1,
            "C066 grants 1 food after harvest with exactly 2 grain");
          assert.equal(after.grain, grainAtFeeding, "no grain is added with exactly 2 grain");
          harvestChecked = true;
        } else if (grainAtFeeding >= 3) {
          assert.equal(after.grain, grainAtFeeding + 1,
            "C066 grants 1 grain after harvest with 3 or more grain");
          harvestChecked = true;
        } else {
          assert.equal(after.food, foodAtFeeding - feedingCost,
            "C066 gives nothing with 0-1 grain");
        }
        view = current;
        continue;
      }
      view = await finishHarvest(api, view);
      continue;
    }
    if (!tuned && HARVEST_ROUNDS.includes(view.public.round) &&
      view.public.active_player === 0 && view.public.workers_placed[0] === 0) {
      const surplus = view.public.players[0].supply.grain - 1;
      if (surplus > 0) {
        view = await api("/api/free", {action: {DiscardGood: {good: "grain", quantity: surplus}}});
      }
      tuned = true;
    }
    const action = safe(view);
    assert.ok(action, `no quiet action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: action[1]});
  }
  assert.equal(harvestChecked, true, "a harvest with exactly 2 grain was reached");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("C066"));
  });
  assert.deepEqual(errors, []);
});
