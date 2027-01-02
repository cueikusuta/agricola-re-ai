"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playMinor, playOccupation, richOccupation, saveReload, start,
} = require("./support/verify-batch24.cjs");

const owner = view => view.public.players[0];

// E074 トネリコの木 (Ash Trees): free minor improvement, prerequisite 2
// cultivated fields. On play, place 5 fences from the supply on this card;
// fences taken from the card are free when building fences.
test("E074: the card holds 5 free fences for the next fencing action", {
  timeout: 300000,
  todo: "E074 の柵5本のカード配置と柵建設の無料化が Web/エンジンに反映されず free_fence_wood が 0 のまま（前提2畑も未検証）",
}, async t => {
  const ctx = await start(t, {
    players: 2,
    cardIds: ["E074", "E2E_SETUP_E074"],
    definitions: {E2E_SETUP_E074: richOccupation("E2E_SETUP_E074", [], {wood: 16})},
  });
  const {api, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && v.hand.includes("E2E_SETUP_E074"),
    idle, 400);
  view = await playOccupation(ctx, "E2E_SETUP_E074");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      !v.decision && !v.harvest && v.hand.includes("E074"),
    idle, 700);
  view = await playMinor(ctx, "E074");
  assert.ok(owner(view).played_cards.includes("E074"));

  view = await driveUntil(api, view,
    v => v.legal.includes("fencing") && v.public.active_player === 0 &&
      !v.decision && !v.harvest,
    idle, 700);
  assert.equal(view.fence_hints?.free_fence_wood, 5,
    "the 5 fences placed on Ash Trees are available as free fence wood");
  const proposal = view.fence_hints.proposals.find(entry => entry.cost_wood <= 5) ??
    view.fence_hints.proposals[0];
  assert.equal(proposal.cost_wood, 0, "a pasture paid from the card fences costs no wood");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("E074"));
  });
  assert.deepEqual(errors, []);
});
