"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation} = require("./support/verify.cjs");
const {drive, idleAction, playMinor, playOccupation, saveReload, start} = require("./support/verify-batch2.cjs");

test("A043: Farmyard Manure places 1 food on each of the next 3 round spaces when a stable is built", {
  timeout: 180000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A043", {wood: 8, food: 8});
  const ctx = await start(t, {cardIds: ["A043", "E2E_SETUP_A043"], definitions: {E2E_SETUP_A043: setup}});
  const {errors, api, reload} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A043");
  view = await drive(api, view, v => v.legal.includes("meeting_place") && !v.decision, v => idleAction(v));
  await reload();
  view = await playMinor(ctx, "A043");
  assert.ok(view.public.players[0].played_cards.includes("A043"));

  view = await drive(api, view,
    v => v.legal.includes("farm_expansion") && !v.decision,
    v => v.legal.includes("forest") ? ["forest", "None"] : idleAction(v));
  await reload();
  const round = view.public.round;
  const cell = view.public.players[0].farm.findIndex(c => c.tile === "Empty" && !c.stable);
  assert.ok(cell >= 0, "an empty farm cell is available");
  view = await api("/api/play", {space: "farm_expansion", detail: {Build: {rooms: [], stables: [cell]}}});
  const after = view.public.players[0];
  assert.equal(after.farm[cell].stable, true, "a stable was built");
  const deliveries = after.round_space_deliveries;
  const playedRound = round;
  for (const target of [playedRound + 1, playedRound + 2, playedRound + 3].filter(r => r <= 14)) {
    assert.ok(deliveries[String(target)], `delivery on round ${target}`);
    assert.equal(deliveries[String(target)][0].card_id, "A043");
    assert.deepEqual(deliveries[String(target)][0].payload, {good: {good: "food", amount: 1}});
  }
  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.players[0].farm[cell].stable, true);
    assert.ok(loaded.public.players[0].round_space_deliveries[String(playedRound + 2)]);
  });
  assert.deepEqual(errors, []);
});
