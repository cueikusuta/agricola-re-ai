"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {advanceUntil, prepare, playOccupation} = require("./support/verify.cjs");

test("E165: Master Huntsman immediately gains 1 boar when played", {
  timeout: 120000,
}, async t => {
  const ctx = await prepare(t, ["E165"], ["E165"]);
  const {page, errors, api, reload} = ctx;
  await reload();
  const view = await advanceUntil(api, ctx.view, v => v.legal.includes("lessons") && !v.decision);
  await reload();
  const boarBefore = view.standings.scores[0].categories.boar;
  const played = await playOccupation(api, page, ctx, "E165");
  assert.ok(played.public.players[0].played_cards.includes("E165"));
  const boarAfter = played.standings.scores[0].categories.boar;
  assert.ok(boarAfter > boarBefore, `boar category ${boarBefore} -> ${boarAfter}`);
  assert.deepEqual(errors, []);
});
