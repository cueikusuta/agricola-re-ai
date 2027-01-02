"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, quietPick, saveReload, setupOccupation, start,
} = require("./support/verify-batch17.cjs");

test("C156: Hoof Caregiver adds 1 cattle to the Cattle Market and gains grain and food per cattle on it", {
  timeout: 300000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C156", {food: 20});
  const ctx = await start(t, {
    players: 4,
    cardIds: ["C156", "E2E_SETUP_C156"],
    definitions: {E2E_SETUP_C156: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C156");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest && v.hand.includes("C156"),
    quietPick, 600);
  const before = view.public.players[0].supply;
  const accBefore = view.public.animal_accumulations?.cattle_market ?? 0;
  view = await playOccupation(ctx, "C156");
  assert.ok(view.public.players[0].played_cards.includes("C156"));
  const accAfter = view.public.animal_accumulations?.cattle_market ?? 0;
  assert.equal(accAfter, accBefore + 1, "1 cattle is added to the Cattle Market");
  const after = view.public.players[0].supply;
  assert.equal(after.grain - before.grain, accAfter, "1 grain per cattle standing on the Cattle Market");
  assert.equal(after.food - before.food, accAfter - 1,
    "1 food per cattle on the Cattle Market, less the 1-food Lessons fee");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("C156"));
    assert.equal(loaded.public.animal_accumulations.cattle_market, accAfter);
    assert.equal(loaded.public.players[0].supply.grain, after.grain);
  });
  assert.deepEqual(errors, []);
});
