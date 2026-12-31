"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, filler, playMinor, playOccupation, plainMinor, plainOccupation, saveReload, start,
} = require("./support/verify-batch20.cjs");

test("D042: Education Bonus rewards the next occupation played after the card", {
  timeout: 360000,
}, async t => {
  const definitions = {
    M1: plainMinor("M1"),
    M2: plainMinor("M2"),
    O1: plainOccupation("O1"),
  };
  const ctx = await start(t, {
    players: 2,
    cardIds: ["D042", "M1", "M2", "O1"],
    definitions,
  });
  const {api, errors} = ctx;
  const choose = filler(["lessons", "meeting_place", "grain_seeds"]);
  let view = ctx.view;
  for (const id of ["M1", "M2"]) {
    view = await driveUntil(api, view,
      v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
        v.hand.includes(id) && !v.decision && !v.harvest,
      choose, 600);
    view = await playMinor(ctx, id);
    assert.ok(view.public.players[0].played_cards.includes(id));
  }
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      v.hand.includes("D042") && !v.decision && !v.harvest,
    choose, 600);
  view = await playMinor(ctx, "D042");
  assert.ok(view.public.players[0].played_cards.includes("D042"));
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.hand.includes("O1") && !v.decision && !v.harvest,
    choose, 600);
  const before = view.public.players[0];
  view = await playOccupation(ctx, "O1");
  const after = view.public.players[0];
  assert.ok(after.played_cards.includes("O1"));
  assert.equal(after.supply.grain - before.supply.grain, 1,
    "the first occupation after D042 grants 1 grain");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("D042"));
    assert.equal(loaded.public.players[0].supply.grain, after.supply.grain);
  });
  assert.deepEqual(errors, []);
});
