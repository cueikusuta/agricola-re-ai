"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveQuiet, fields, neighborHand, playMinor, playOccupation, saveReload, setupOccupation, start,
} = require("./support/verify-batch14.cjs");

test("C017: Newly-Plowed Field plows one extra field when exactly three fields exist", {
  timeout: 300000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C017", {food: 10}, [
    {OnPlayPlowField: {fields: 3, adjacent: false, vegetable_only: false}},
  ]);
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C017", "E2E_SETUP_C017"],
    definitions: {E2E_SETUP_C017: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C017");
  assert.equal(fields(view.public.players[0]).length, 3, "three fields stand before the play");

  view = await driveQuiet(ctx, view,
    v => v.public.round >= 2 && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && v.legal.includes("meeting_place") &&
      !v.decision && !v.harvest);
  view = await playMinor(ctx, "C017");
  const after = view.public.players[0];
  assert.equal(fields(after).length, 4, "C017 plows one additional field");
  assert.ok(after.played_cards.includes("C017"), "C017 stays in the owner's played area");
  assert.equal((await neighborHand(ctx)).includes("C017"), false, "C017 does not pass left");
  await saveReload(ctx, loaded => {
    assert.equal(fields(loaded.public.players[0]).length, 4);
    assert.ok(loaded.public.players[0].played_cards.includes("C017"));
  });
  assert.deepEqual(errors, []);
});
