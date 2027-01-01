"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, saveReload, setupOccupation, start,
} = require("./support/verify-batch12.cjs");

function quietPick(v) {
  const space = ["fishing", "day_laborer", "grain_seeds", "reed_bank"].find(id => v.legal.includes(id));
  return space ? [space, "None"] : null;
}

test("B117: Informant gains 1 wood on play and 1 wood after a work phase with more stone than clay", {
  timeout: 180000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B117", {food: 20, stone: 2});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["B117", "E2E_SETUP_B117"],
    definitions: {E2E_SETUP_B117: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B117");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quietPick);
  const woodBeforePlay = view.public.players[0].supply.wood;
  view = await playOccupation(ctx, "B117");
  assert.ok(view.public.players[0].played_cards.includes("B117"));
  const afterPlay = view.public.players[0].supply;
  assert.equal(afterPlay.wood, woodBeforePlay + 1, "+1 wood on play");
  assert.ok(afterPlay.stone > afterPlay.clay, "stone is greater than clay in supply");

  const woodAfterPlay = afterPlay.wood;
  const round = view.public.round;
  view = await driveUntil(api, view, v => v.public.round > round, quietPick, 400);
  assert.equal(view.public.players[0].supply.wood, woodAfterPlay + 1,
    "B117 adds 1 wood after the work phase when stone exceeds clay");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B117"));
  });
  assert.deepEqual(errors, []);
});
