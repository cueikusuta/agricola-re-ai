"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  finishHarvest, openHand, playOccupation, richOccupation, saveReload, start,
} = require("./support/verify-batch25.cjs");

// E119 土地相続人 (Land Heir): if played in round 4 or before, place 4 wood
// and 4 clay on the round-9 space; at the start of round 9, gain them.
test("E119: playing in round 2 delivers 4 wood and 4 clay at the start of round 9", {
  timeout: 300000,
}, async t => {
  const ctx = await start(t, {
    players: 2,
    cardIds: ["E119", "E2E_SETUP_E119"],
    definitions: {E2E_SETUP_E119: richOccupation("E2E_SETUP_E119")},
  });
  const {api, errors} = ctx;
  let view = await openHand(ctx, "E2E_SETUP_E119", "E119");
  assert.ok(view.public.round <= 4);
  view = await playOccupation(ctx, "E119");
  assert.ok(view.public.players[0].played_cards.includes("E119"));
  let before = null;
  for (let step = 0; step < 2000; step++) {
    if (view.harvest) {
      view = await finishHarvest(api, view);
      continue;
    }
    if (view.public.round >= 9) break;
    assert.equal(view.decision, null);
    if (view.public.round === 8) before = view;
    const space = ["fishing", "day_laborer", "grain_seeds", "sheep_market", "traveling_players"]
      .find(id => view.legal.includes(id));
    assert.ok(space, `a wood- and clay-neutral space at round ${view.public.round}`);
    view = await api("/api/play", {space, detail: "None"});
  }
  assert.equal(view.public.round, 9);
  assert.ok(before, "a round-8 state was observed");
  assert.equal(view.public.players[0].supply.wood, before.public.players[0].supply.wood + 4,
    "round space 9 pays out the 4 placed wood");
  assert.equal(view.public.players[0].supply.clay, before.public.players[0].supply.clay + 4,
    "round space 9 pays out the 4 placed clay");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("E119"));
    assert.equal(loaded.public.round, 9);
  });
  assert.deepEqual(errors, []);
});
