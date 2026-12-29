"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {advanceUntil, prepare, playOccupation} = require("./support/verify.cjs");

function picklerWood(round) {
  const remaining = 15 - round;
  if (remaining >= 9) return 4;
  if (remaining >= 6) return 3;
  if (remaining >= 3) return 2;
  if (remaining >= 1) return 1;
  return 0;
}

test("E135: Pickler immediately gains wood by the number of remaining rounds", {
  timeout: 120000,
}, async t => {
  const ctx = await prepare(t, ["E135"], ["E135"]);
  const {page, errors, api, reload} = ctx;
  await reload();
  const view = await advanceUntil(api, ctx.view, v => v.legal.includes("lessons") && !v.decision);
  await reload();
  const before = view.public.players[0];
  const played = await playOccupation(api, page, ctx, "E135");
  const after = played.public.players[0];
  assert.ok(after.played_cards.includes("E135"));
  assert.equal(after.supply.wood, before.supply.wood + picklerWood(view.public.round),
    `round ${view.public.round} wood table`);
  assert.deepEqual(errors, []);
});
