"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {advanceUntil, prepare, playOccupation} = require("./support/verify.cjs");

test("E116: Fir Cutter immediately gains 1 food when played", {
  timeout: 120000,
}, async t => {
  const ctx = await prepare(t, ["E116"], ["E116"]);
  const {page, errors, api, reload} = ctx;
  await reload();
  const view = await advanceUntil(api, ctx.view, v => v.legal.includes("lessons") && !v.decision);
  await reload();
  const before = view.public.players[0];
  const played = await playOccupation(api, page, ctx, "E116");
  const after = played.public.players[0];
  assert.ok(after.played_cards.includes("E116"));
  assert.equal(after.supply.food, before.supply.food + 1, "immediate 1 food");
  assert.deepEqual(errors, []);
});
