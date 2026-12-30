"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, quietPick, saveReload, setupOccupation, start,
} = require("./support/verify-batch17.cjs");

test("C129: Second Spouse still allows Urgent Wish for Children after another player's first worker", {
  timeout: 300000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C129", {food: 20});
  const ctx = await start(t, {
    players: 4,
    cardIds: ["C129", "E2E_SETUP_C129"],
    definitions: {E2E_SETUP_C129: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C129");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest && v.hand.includes("C129"),
    quietPick, 600);
  view = await playOccupation(ctx, "C129");
  assert.ok(view.public.players[0].played_cards.includes("C129"));

  view = await driveUntil(api, view,
    v => v.public.round >= 12 && v.public.c129_urgent_wish_first_worker !== null &&
      v.public.c129_urgent_wish_first_worker !== undefined &&
      v.public.c129_urgent_wish_first_worker !== 0 &&
      v.legal.includes("family_growth_no_room") && !v.decision && !v.harvest,
    quietPick, 1400);
  assert.ok(view.public.used.includes("family_growth_no_room"),
    "another player's first worker already occupies Urgent Wish for Children");
  const before = view.public.players[0].family;
  view = await api("/api/play", {space: "family_growth_no_room", detail: "None"});
  assert.equal(view.public.players[0].family, before + 1, "the family still grows");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("C129"));
    assert.equal(loaded.public.players[0].family, view.public.players[0].family);
  });
  assert.deepEqual(errors, []);
});
