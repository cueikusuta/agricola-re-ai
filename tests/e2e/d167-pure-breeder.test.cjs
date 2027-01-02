"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  animalCount, driveUntil, finishHarvest, idle, playOccupation, richOccupation, saveReload, start,
} = require("./support/verify-batch23.cjs");

// D167 純血種の育成者 (Pure Breeder): 4-player occupation, free, 0 points.
// On play: gain 1 wood. At the end of each round without a harvest, breed
// exactly 1 eligible animal type (this is not a breeding phase).
test("D167: on play gains 1 wood and breeds one sheep at the end of round 2", {
  timeout: 300000,
}, async t => {
  const ctx = await start(t, {
    players: 4,
    cardIds: ["D167", "E2E_SETUP_D167"],
    definitions: {
      E2E_SETUP_D167: richOccupation("E2E_SETUP_D167", [
        {OnPlayBuildStable: {amount: 2, wood_cost: 0, scope: "any_site"}},
        {OnPlayGainAnimal: {animal: "sheep", amount: 2}},
      ]),
    },
  });
  const {api, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && v.hand.includes("D167"),
    idle, 400);
  const woodBefore = view.public.players[0].supply.wood;
  view = await playOccupation(ctx, "D167");
  assert.ok(view.public.players[0].played_cards.includes("D167"));
  assert.equal(view.public.players[0].supply.wood, woodBefore + 1, "gains 1 wood on play");

  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      !v.decision && !v.harvest && v.hand.includes("E2E_SETUP_D167"),
    idle, 600);
  view = await playOccupation(ctx, "E2E_SETUP_D167");
  assert.equal(animalCount(view.public.players[0], "sheep"), 2, "the setup delivers 2 sheep");
  const roundBefore = view.public.round;

  let current = view;
  for (let step = 0; step < 400 && current.public.round === roundBefore; step++) {
    if (current.decision) throw new Error(`unexpected decision ${current.decision.type}`);
    if (current.harvest) { current = await finishHarvest(api, current); continue; }
    const action = idle(current);
    assert.ok(action, `no filler action at round ${current.public.round}`);
    current = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
  }
  assert.ok(current.public.round > roundBefore, "the round ended");
  assert.equal(animalCount(current.public.players[0], "sheep"), 3,
    "the non-harvest round end bred exactly one sheep");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("D167"));
    assert.equal(animalCount(loaded.public.players[0], "sheep"), 3);
  });
  assert.deepEqual(errors, []);
});
