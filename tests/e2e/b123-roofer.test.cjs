"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, setupOccupation, start,
} = require("./support/verify-batch12.cjs");

function quietPick(v) {
  const space = ["fishing", "day_laborer", "grain_seeds", "reed_bank"].find(id => v.legal.includes(id));
  return space ? [space, "None"] : null;
}

// Known Web gap: B123's printed exchange is optional (pay 1 food for 1 stone
// per room). The engine applies it automatically whenever 1 food is
// affordable, with decision null, so the Web never offers accept or decline.
test("B123: Roofer offers the optional 1 food for 1 stone per room exchange", {
  timeout: 180000,
  todo: "B123 auto-pays 1 food for stone with decision null and never offers the optional exchange",
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B123", {food: 20});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["B123", "E2E_SETUP_B123"],
    definitions: {E2E_SETUP_B123: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B123");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quietPick);
  const before = view.public.players[0].supply;
  view = await playOccupation(ctx, "B123");
  assert.ok(view.public.players[0].played_cards.includes("B123"));
  assert.ok(view.decision, "B123 must ask whether to pay 1 food for 1 stone per room");
  assert.equal(view.public.players[0].supply.stone, before.stone, "stone is not granted before the choice");
  assert.deepEqual(errors, []);
});
