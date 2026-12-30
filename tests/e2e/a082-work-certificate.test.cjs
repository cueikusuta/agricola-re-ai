"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation} = require("./support/verify.cjs");
const {drive, finishHarvestApi, idleAction, playMinor, playOccupation, start} = require("./support/verify-batch2.cjs");

test("A082: Work Certificate offers the optional building-resource take after an action space", {
  timeout: 180000,
}, async t => {
  const minor = {id: "E2E_EXTRA_O", kind: "occupation", cost: [], points: 0, effects: []};
  const setup = setupOccupation("E2E_SETUP_A082", {food: 30});
  const ctx = await start(t, {
    cardIds: ["A082", "E2E_SETUP_A082"],
    definitions: {E2E_SETUP_A082: setup, E2E_EXTRA_O: minor},
  });
  const {api} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A082");
  view = await drive(api, view, v => v.legal.includes("meeting_place") && !v.decision, v => idleAction(v));
  view = await playMinor(ctx, "A082");
  assert.ok(view.public.players[0].played_cards.includes("A082"));
  const safeSpaces = [
    "day_laborer", "fishing", "grain_seeds", "resource_market",
    "traveling_players", "hollow",
  ];
  let decision = null;
  for (let step = 0; step < 40 && !view.public.finished && !decision; step++) {
    if (view.harvest) {
      view = await finishHarvestApi(api, view);
      continue;
    }
    const space = safeSpaces.find(id => view.legal.includes(id));
    assert.ok(space, "an idle space exists to advance the round");
    view = await api("/api/play", {space, detail: "None"});
    if (view.decision) decision = view.decision;
  }
  assert.ok(decision, "A082 must offer the optional building-resource take decision once a pile holds 4+");
  assert.equal(decision.type, "a082_take_building_resource");
});
