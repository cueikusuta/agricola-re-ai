"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playMinor, safe, saveReload, start,
} = require("./support/verify-batch12.cjs");

// Known Web gap: C040's OnPlayPayAlternativeCost is not in the Web
// explicitMinorPayments map, so the minor form sends PlayMinor without the
// required PlayMinorChoice; the server rejects the play.
test("C040: Canvas Sack is paid with grain or reed and grants 1 vegetable or 4 wood", {
  timeout: 180000,
  todo: "the Web minor form has no C040 payment choice and sends PlayMinor; the server rejects with 'card requires a choice: use PlayMinorChoice with the chosen option'",
}, async t => {
  const setup = {
    id: "E2E_SETUP_C040", kind: "minor_improvement", cost: [], points: 0,
    effects: [
      {OnPlayGain: {good: "grain", amount: 1}},
      {OnPlayGain: {good: "reed", amount: 1}},
    ],
  };
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C040", "E2E_SETUP_C040"],
    definitions: {E2E_SETUP_C040: setup},
  });
  const {api, errors} = ctx;
  let view = await ctx.view;
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, safe, 400);
  view = await playMinor(ctx, "E2E_SETUP_C040");
  assert.equal(view.public.players[0].played_cards.length, 1);

  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, safe, 400);
  assert.equal(view.public.players[0].played_cards.filter(id => id.startsWith("E2E_SETUP")).length, 1);
  const before = view.public.players[0].supply;
  view = await playMinor(ctx, "C040");
  assert.ok(view.public.players[0].played_cards.includes("C040"));
  const after = view.public.players[0].supply;
  const paidGrain = after.grain === before.grain - 1;
  const paidReed = after.reed === before.reed - 1;
  assert.ok(paidGrain || paidReed, "C040 is paid with 1 grain or 1 reed");
  if (paidGrain) {
    assert.equal(after.vegetable, before.vegetable + 1, "paying grain gains 1 vegetable");
  } else {
    assert.equal(after.wood, before.wood + 4, "paying reed gains 4 wood");
  }

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("C040"));
  });
  assert.deepEqual(errors, []);
});
