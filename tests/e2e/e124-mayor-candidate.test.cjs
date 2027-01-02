"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {advanceUntil, prepare, playOccupation, saveReload} = require("./support/verify.cjs");

test("E124: Mayor Candidate immediately gains 2 wood and 2 stone when played", {
  timeout: 120000,
}, async t => {
  const ctx = await prepare(t, ["E124"], ["E124"]);
  const {page, errors, api, reload} = ctx;
  await reload();
  const view = await advanceUntil(api, ctx.view, v => v.legal.includes("lessons") && !v.decision);
  await reload();
  const before = view.public.players[0];
  const played = await playOccupation(api, page, ctx, "E124");
  const after = played.public.players[0];
  assert.ok(after.played_cards.includes("E124"));
  assert.equal(after.supply.wood, before.supply.wood + 2, "immediate 2 wood");
  assert.equal(after.supply.stone, before.supply.stone + 2, "immediate 2 stone");
  const preSave = await (await page.request.get(new URL("/api/state", page.url()).href)).json();
  const restored = await saveReload(page);
  assert.deepEqual(restored.view.public.players[0].supply, preSave.public.players[0].supply, "save -> load restores the supply");
  assert.deepEqual(errors, []);
});
