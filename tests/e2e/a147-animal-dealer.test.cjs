"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  animalCount, driveUntil, playOccupation, safe, setupOccupation, start,
} = require("./support/verify-batch7.cjs");

test("A147: Animal Dealer offers the optional 1-food purchase of the same animal", {
  timeout: 180000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A147", {food: 30});
  const ctx = await start(t, {
    players: 3,
    cardIds: ["A147", "E2E_SETUP_A147"],
    definitions: {E2E_SETUP_A147: setup},
  });
  const {api} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A147");
  view = await playOccupation(ctx, "A147", "extra_lessons");
  assert.ok(view.public.players[0].played_cards.includes("A147"));
  view = await driveUntil(api, view, v => v.legal.includes("sheep_market"), safe);
  const sheep = view.public.animal_accumulations?.sheep_market ?? 0;
  assert.ok(sheep >= 1, "the Sheep Market holds sheep");
  view = await api("/api/play", {
    space: "sheep_market",
    detail: {Animals: {animal: "sheep", to_pastures: [], to_stables: [], pet: false, cook: 0, discard: sheep, to_cards: []}},
  });
  assert.ok(view.decision, "an optional same-animal purchase decision is offered");
  assert.equal(view.decision.type, "a147_animal_purchase");
  assert.equal(view.decision.source_card, "A147");
  assert.equal(view.decision.animal, "sheep");
  assert.equal(view.decision.cost, 1);
  const before = view.public.players[0];
  const next = await api("/api/decision", {
    decision_id: view.decision.decision_id,
    option: 0,
  });
  const after = next.public.players[0];
  assert.equal(after.supply.food, before.supply.food - 1, "pays 1 food");
  assert.equal(
    animalCount(after, "sheep"),
    animalCount(before, "sheep") + 1,
    "gains one extra sheep",
  );
});
