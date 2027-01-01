"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, playOccupation, saveReload, setupOccupation, start, quietPick,
} = require("./support/verify-batch17.cjs");

const pick = view => {
  const space = ["reed_bank", "forest", "copse", "grove", "fishing", "grain_seeds"]
    .find(id => view.legal.includes(id));
  return space ? [space, "None"] : null;
};

test("C123: Freemason gains 2 clay at the work-phase start in a 2-room clay house", {
  timeout: 240000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C123",
    {food: 20, wood: 10, clay: 10, reed: 10, stone: 10, grain: 5, vegetable: 3});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C123", "E2E_SETUP_C123"],
    definitions: {E2E_SETUP_C123: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C123");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest && v.hand.includes("C123"),
    pick, 400);
  view = await playOccupation(ctx, "C123");
  assert.ok(view.public.players[0].played_cards.includes("C123"));

  view = await driveUntil(api, view,
    v => v.legal.includes("house_redevelopment") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest,
    pick, 400);
  view = await api("/api/play", {
    space: "house_redevelopment",
    detail: {RenovateDetailed: {
      bonus_improvement: null, instant_baking: [], purchase_mode: "Auto", pastures: [], occupancy: null,
    }},
  });
  assert.equal(view.public.players[0].house, "clay", "renovated to a clay house");
  assert.equal(view.public.players[0].farm.filter(cell => cell.tile === "Room").length, 2,
    "the house still has 2 rooms");
  const clayBefore = view.public.players[0].supply.clay;
  const round = view.public.round;

  for (let step = 0; step < 200 && view.public.round === round; step++) {
    assert.equal(view.decision, null, "no unexpected decision");
    if (view.harvest) { view = await finishHarvest(api, view); continue; }
    const action = pick(view) ?? quietPick(view);
    assert.ok(action, `no action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
  }
  assert.ok(view.public.round > round, "the next round started");
  assert.equal(view.public.players[0].supply.clay - clayBefore, 2,
    "C123 grants 2 clay at the start of the work phase");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("C123"));
    assert.equal(loaded.public.players[0].supply.clay, view.public.players[0].supply.clay);
  });
  assert.deepEqual(errors, []);
});
