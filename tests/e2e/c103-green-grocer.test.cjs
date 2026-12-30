"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, playOccupation, setupOccupation, start, quietPick,
} = require("./support/verify-batch17.cjs");

const pick = view => {
  const space = ["clay_pit", "reed_bank", "forest", "copse", "grove", "hollow"]
    .find(id => view.legal.includes(id));
  return space ? [space, "None"] : null;
};

test("C103: Green Grocer offers the owner a choice among its six round-start exchanges", {
  timeout: 240000,
  todo: "C103's start-of-round exchange is not presented as a choice: the engine applies the first affordable food/grain exchange deterministically, skips all animal options, and never lets the owner decline.",
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C103", {food: 20, grain: 5});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C103", "E2E_SETUP_C103"],
    definitions: {E2E_SETUP_C103: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C103");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest && v.hand.includes("C103"),
    pick, 400);
  view = await playOccupation(ctx, "C103");
  assert.ok(view.public.players[0].played_cards.includes("C103"));

  const round = view.public.round;
  const foodBefore = view.public.players[0].supply.food;
  const grainBefore = view.public.players[0].supply.grain;
  for (let step = 0; step < 200 && view.public.round === round && !view.decision; step++) {
    if (view.harvest) { view = await finishHarvest(api, view); continue; }
    const action = pick(view) ?? quietPick(view);
    assert.ok(action, `no action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
  }
  assert.ok(view.public.round > round || view.decision, "the next round opened");
  assert.equal(view.decision?.source_card, "C103",
    "C103 must offer the owner a choice before any exchange resolves");
  assert.equal(view.public.players[0].supply.food, foodBefore,
    "no food is paid before the owner chooses");
  assert.equal(view.public.players[0].supply.grain, grainBefore,
    "no grain is gained before the owner chooses");
  assert.deepEqual(errors, []);
});
