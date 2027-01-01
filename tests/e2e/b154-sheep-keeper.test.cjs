"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, playOccupation, quiet, saveReload, setupOccupation, start,
} = require("./support/verify-batch13.cjs");

test("B154: Sheep Keeper pays 3 bonus points and 2 food when the farm reaches 7 sheep", {
  timeout: 360000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B154", {food: 25, wood: 10});
  const ctx = await start(t, {
    players: 4,
    cardIds: ["B154", "E2E_SETUP_B154"],
    definitions: {E2E_SETUP_B154: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B154");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quiet);
  view = await playOccupation(ctx, "B154");
  assert.ok(view.public.players[0].played_cards.includes("B154"));

  view = await driveUntil(api, view,
    v => v.legal.includes("fencing") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quiet, 300);
  view = await api("/api/play", {space: "fencing", detail: {Fence: {pastures: [[6, 7, 11, 12]]}}});
  assert.equal(view.public.players[0].pastures.length, 1, "a 4-cell pasture holds the sheep");

  let triggered = false;
  let guard = 0;
  while (!view.public.finished && guard++ < 500 && !triggered) {
    if (view.harvest) { view = await finishHarvest(api, view); continue; }
    if (view.decision) throw new Error(`unexpected decision ${view.decision.type}`);
    const accumulated = view.public.animal_accumulations?.sheep_market ?? 0;
    if (view.legal.includes("sheep_market") && accumulated > 0) {
      const before = view.public.players[0].pastures.reduce((total, pasture) => total + pasture.quantity, 0);
      const foodBefore = view.public.players[0].supply.food;
      view = await api("/api/play", {
        space: "sheep_market",
        detail: {Animals: {
          animal: "sheep", to_pastures: [[0, accumulated]], to_stables: [],
          pet: false, cook: 0, discard: 0, to_cards: [],
        }},
      });
      const after = view.public.players[0].pastures.reduce((total, pasture) => total + pasture.quantity, 0);
      if (before < 7 && after >= 7) {
        assert.equal(view.public.players[0].supply.food, foodBefore + 2,
          "B154 grants 2 food when the sheep count reaches 7");
        assert.equal(view.public.players[0].animal_acquisition_bonus_points, 3,
          "B154 records 3 bonus points when the sheep count reaches 7");
        triggered = true;
      }
      continue;
    }
    const action = quiet(view);
    assert.ok(action, `no quiet action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
  }
  assert.equal(triggered, true, "the farm reached 7 sheep");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B154"));
    assert.equal(loaded.public.players[0].animal_acquisition_bonus_points, 3,
      "the B154 bonus points survive save/reload");
  });
  assert.deepEqual(errors, []);
});
