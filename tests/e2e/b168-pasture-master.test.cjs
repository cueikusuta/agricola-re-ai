"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, playOccupation, quiet, saveReload, setupOccupation, start,
} = require("./support/verify-batch13.cjs");

test("B168: Pasture Master gains 2 food and an extra animal per stabled pasture on renovation", {
  timeout: 360000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B168", {food: 25, wood: 15, reed: 10, clay: 10});
  const ctx = await start(t, {
    players: 4,
    cardIds: ["B168", "E2E_SETUP_B168"],
    definitions: {E2E_SETUP_B168: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B168");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quiet);
  view = await playOccupation(ctx, "B168");
  assert.ok(view.public.players[0].played_cards.includes("B168"));

  view = await driveUntil(api, view,
    v => v.legal.includes("fencing") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quiet, 300);
  view = await api("/api/play", {space: "fencing", detail: {Fence: {pastures: [[6, 7, 11, 12]]}}});
  assert.equal(view.public.players[0].pastures.length, 1, "one pasture was built");

  view = await driveUntil(api, view,
    v => v.legal.includes("farm_expansion") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quiet, 300);
  view = await api("/api/play", {space: "farm_expansion", detail: {Build: {rooms: [], stables: [6]}}});
  assert.equal(view.public.players[0].farm[6].stable, true, "a stable was built inside the pasture");

  let guard = 0;
  while (!view.public.finished && guard++ < 400) {
    if (view.harvest) { view = await finishHarvest(api, view); continue; }
    if (view.decision) throw new Error(`unexpected decision ${view.decision.type}`);
    const accumulated = view.public.animal_accumulations?.sheep_market ?? 0;
    if (view.legal.includes("sheep_market") && accumulated > 0) {
      view = await api("/api/play", {
        space: "sheep_market",
        detail: {Animals: {
          animal: "sheep", to_pastures: [[0, accumulated]], to_stables: [],
          pet: false, cook: 0, discard: 0, to_cards: [],
        }},
      });
      break;
    }
    const action = quiet(view);
    assert.ok(action, `no quiet action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
  }
  assert.equal(view.public.players[0].pastures[0].quantity, 1, "one sheep lives in the stabled pasture");

  view = await driveUntil(api, view,
    v => v.legal.includes("house_redevelopment") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quiet, 400);
  const foodBefore = view.public.players[0].supply.food;
  view = await api("/api/play", {
    space: "house_redevelopment",
    detail: {RenovateDetailed: {
      bonus_improvement: null, instant_baking: [], purchase_mode: "Auto", pastures: [], occupancy: null,
    }},
  });
  assert.equal(view.public.players[0].house, "clay", "the renovation completed");
  assert.equal(view.public.players[0].supply.food, foodBefore + 2, "B168 grants 2 food on renovation");
  const sheepAfter = view.public.players[0].pastures.reduce((total, pasture) => total + pasture.quantity, 0);
  assert.equal(sheepAfter, 2, "B168 adds 1 sheep from the stabled pasture");
  const foodAfter = view.public.players[0].supply.food;

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B168"));
    assert.equal(loaded.public.players[0].house, "clay");
    assert.equal(loaded.public.players[0].supply.food, foodAfter,
      "the B168 food survives save/reload");
    assert.equal(loaded.public.players[0].pastures.reduce((total, pasture) => total + pasture.quantity, 0), 2,
      "the extra stabled-pasture animal survives save/reload");
  });
  assert.deepEqual(errors, []);
});
