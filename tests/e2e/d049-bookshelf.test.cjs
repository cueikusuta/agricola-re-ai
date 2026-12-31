"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, filler, playMinor, playOccupation, plainOccupation, richSetup, saveReload, start,
} = require("./support/verify-batch20.cjs");

test("D049: Bookshelf gains 3 food immediately before each later occupation play", {
  timeout: 360000,
}, async t => {
  const setup = richSetup("E2E_SETUP_D049");
  const definitions = {
    E2E_SETUP_D049: setup,
    O1: plainOccupation("O1"),
    O2: plainOccupation("O2"),
    O3: plainOccupation("O3"),
  };
  const ctx = await start(t, {
    players: 2,
    cardIds: ["D049", "E2E_SETUP_D049", "O1", "O2", "O3"],
    definitions,
  });
  const {api, errors} = ctx;
  const choose = filler(["lessons", "meeting_place"]);
  let view = ctx.view;
  for (const id of ["E2E_SETUP_D049", "O1", "O2"]) {
    view = await driveUntil(api, view,
      v => v.legal.includes("lessons") && v.public.active_player === 0 &&
        v.hand.includes(id) && !v.decision && !v.harvest,
      choose, 600);
    view = await playOccupation(ctx, id, "lessons");
  }
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      v.hand.includes("D049") && !v.decision && !v.harvest,
    choose, 600);
  view = await playMinor(ctx, "D049");
  assert.ok(view.public.players[0].played_cards.includes("D049"));
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.hand.includes("O3") && !v.decision && !v.harvest,
    choose, 600);
  const before = view.public.players[0];
  view = await playOccupation(ctx, "O3");
  const after = view.public.players[0];
  assert.ok(after.played_cards.includes("O3"));
  assert.equal(after.supply.food - before.supply.food, 2,
    "Bookshelf grants 3 food before the occupation play, net of the 1-food Lessons fee");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("O3"));
    assert.equal(loaded.public.players[0].supply.food, after.supply.food);
  });
  assert.deepEqual(errors, []);
});
