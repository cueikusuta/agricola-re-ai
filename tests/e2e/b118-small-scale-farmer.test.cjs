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

test("B118: Small-scale Farmer gains 1 wood at round start while living in exactly 2 rooms", {
  timeout: 180000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B118", {food: 20});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["B118", "E2E_SETUP_B118"],
    definitions: {E2E_SETUP_B118: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B118");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quietPick);
  const rooms = view.public.players[0].farm.filter(cell => cell.tile === "Room").length;
  assert.equal(rooms, 2, "the player starts with exactly 2 rooms");
  view = await playOccupation(ctx, "B118");
  assert.ok(view.public.players[0].played_cards.includes("B118"));
  const woodAfterPlay = view.public.players[0].supply.wood;
  const round = view.public.round;
  view = await driveUntil(api, view, v => v.public.round > round, quietPick, 400);
  assert.equal(view.public.players[0].supply.wood, woodAfterPlay + 1,
    "B118 adds 1 wood at round start with exactly 2 rooms");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B118"));
  });
  assert.deepEqual(errors, []);
});
