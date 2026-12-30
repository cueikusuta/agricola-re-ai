"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation} = require("./support/verify.cjs");
const {drive, idleAction, playMinor, playOccupation, saveReload, start} = require("./support/verify-batch2.cjs");

test("A117: Wood Carrier grants 1 wood for each improvement in front when played", {
  timeout: 180000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A117", {food: 10});
  const minor = {
    id: "E2E_MINOR_A117", kind: "minor_improvement", cost: [], points: 0, effects: [],
  };
  const ctx = await start(t, {
    cardIds: ["A117", "E2E_SETUP_A117", "E2E_MINOR_A117"],
    definitions: {E2E_SETUP_A117: setup, E2E_MINOR_A117: minor},
  });
  const {errors, api, reload} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A117");
  view = await drive(api, view, v => v.legal.includes("meeting_place") && !v.decision, v => idleAction(v));
  await reload();
  view = await playMinor(ctx, "E2E_MINOR_A117");
  assert.ok(view.public.players[0].played_cards.includes("E2E_MINOR_A117"),
    "one improvement is in front of the player");
  assert.equal(view.public.players[0].played_cards.filter(id => id !== "E2E_SETUP_A117").length, 1);

  view = await drive(api, view, v => v.legal.includes("lessons") && !v.decision, v => idleAction(v));
  await reload();
  const woodBefore = view.public.players[0].supply.wood;
  view = await playOccupation(ctx, "A117");
  const after = view.public.players[0];
  assert.ok(after.played_cards.includes("A117"));
  assert.equal(after.supply.wood, woodBefore + 1,
    "A117 grants 1 wood for the one improvement in front");
  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.players[0].supply.wood, after.supply.wood);
    assert.ok(loaded.public.players[0].played_cards.includes("A117"));
  });
  assert.deepEqual(errors, []);
});
