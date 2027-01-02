"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation} = require("./support/verify.cjs");
const {
  buyMajorViaUi, drive, idleAction, playMinor, playOccupation, saveReload, start,
} = require("./support/verify-b-batch.cjs");

test("B031: Pottery Yard requires Pottery, prints 1 point, and scores 2 bonus points with two adjacent unused spaces", {
  timeout: 180000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B031", {clay: 2, stone: 3});
  const ctx = await start(t, {cardIds: ["B031", "E2E_SETUP_B031"], definitions: {E2E_SETUP_B031: setup}});
  const {errors, api} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B031");
  view = await drive(api, view, v => v.legal.includes("meeting_place") && !v.decision, v => idleAction(v));
  view = await drive(api, view,
    v => v.legal.includes("major_improvement") && !v.decision, v => idleAction(v), 120);
  view = await buyMajorViaUi(ctx, "pottery");
  assert.ok(view.public.players[0].improvements.includes("pottery"), "Pottery satisfies the prerequisite");

  view = await drive(api, view, v => v.legal.includes("meeting_place") && !v.decision, v => idleAction(v), 120);
  view = await playMinor(ctx, "B031");
  const after = view.public.players[0];
  assert.ok(after.played_cards.includes("B031"));
  assert.equal(after.card_points, 1, "1 printed victory point");
  assert.equal(view.standings.scores[0].categories.card_bonus, 2,
    "at least two adjacent unused farm spaces grant 2 bonus points at scoring");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B031"));
    assert.equal(loaded.standings.scores[0].categories.card_bonus, 2);
  });
  assert.deepEqual(errors, []);
});
