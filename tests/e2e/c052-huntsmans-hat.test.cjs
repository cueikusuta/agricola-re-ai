"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playMinor, playOccupation, saveReload, setupOccupation, start,
} = require("./support/verify-batch12.cjs");

function quietPick(v) {
  const space = ["day_laborer", "fishing", "reed_bank", "clay_pit", "grain_seeds"]
    .find(id => v.legal.includes(id));
  return space ? [space, "None"] : null;
}

test("C052: Huntsman's Hat grants 1 food for each new boar gained from an action space", {
  timeout: 240000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C052",
    {food: 20, wood: 8, clay: 10, stone: 5, reed: 3});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C052", "E2E_SETUP_C052"],
    definitions: {E2E_SETUP_C052: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C052");

  view = await driveUntil(api, view,
    v => v.legal.includes("major_improvement") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quietPick, 400);
  view = await api("/api/play", {
    space: "major_improvement",
    detail: {BuyWithMode: {improvement: "fireplace2", instant_baking: [], mode: "Auto"}},
  });
  assert.ok(view.public.players[0].improvements.includes("fireplace2"));

  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quietPick, 400);
  view = await playMinor(ctx, "C052");
  assert.ok(view.public.players[0].played_cards.includes("C052"));

  view = await driveUntil(api, view,
    v => v.legal.includes("pig_market") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest &&
      (v.public.animal_accumulations?.pig_market ?? 0) >= 1, quietPick, 400);
  const boars = view.public.animal_accumulations.pig_market;
  const foodBefore = view.public.players[0].supply.food;
  view = await api("/api/play", {
    space: "pig_market",
    detail: {Animals: {
      animal: "boar", to_pastures: [], to_stables: [], pet: true,
      cook: 0, discard: boars - 1, to_cards: [],
    }},
  });
  assert.equal(view.public.players[0].pet, "boar", "the owner keeps one boar");
  assert.equal(view.public.players[0].supply.food, foodBefore + boars,
    `C052 grants 1 food per new boar (${boars})`);

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("C052"));
  });
  assert.deepEqual(errors, []);
});
