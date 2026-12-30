"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playOccupation, richOccupation, saveReload, start,
} = require("./support/verify-batch24.cjs");

const owner = view => view.public.players[0];
const stableCount = view => owner(view).farm.filter(cell => cell.stable).length;

// E089 厩大工 (Stallwright): occupation, free. After playing your 2nd, 3rd, 5th
// and 7th occupation (including this card), build 1 stable for free.
test("E089: playing it as the second occupation builds a free stable", {
  timeout: 300000,
}, async t => {
  const ctx = await start(t, {
    players: 2,
    cardIds: ["E089", "E2E_SETUP_E089"],
    definitions: {E2E_SETUP_E089: richOccupation("E2E_SETUP_E089")},
  });
  const {api, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && v.hand.includes("E2E_SETUP_E089"),
    idle, 400);
  view = await playOccupation(ctx, "E2E_SETUP_E089");
  assert.equal(stableCount(view), 0, "no stable before Stallwright");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      !v.decision && !v.harvest && v.hand.includes("E089"),
    idle, 700);
  const woodBefore = owner(view).supply.wood;
  view = await playOccupation(ctx, "E089");
  assert.ok(owner(view).played_cards.includes("E089"));
  assert.equal(stableCount(view), 1, "a stable is built when the second occupation lands");
  assert.equal(owner(view).supply.wood, woodBefore, "the stable costs no wood");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("E089"));
    assert.equal(stableCount(loaded), 1);
  });
  assert.deepEqual(errors, []);
});
