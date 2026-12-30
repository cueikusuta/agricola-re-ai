"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, safe, setupOccupation, start,
} = require("./support/verify-batch7.cjs");

// Known gap: A147's after-animal-market optional purchase
// (`AfterAnimalMarketOptionalBuySameAnimal`) is not presented by the Web.
// After using the Sheep Market the browser response carries
// `decision: null`, so the owner never gets the 1-food -> 1 extra sheep
// choice. Enable once the optional Web decision is wired.
test("A147: Animal Dealer offers the optional 1-food purchase of the same animal", {
  timeout: 180000,
  todo: "A147's optional animal-market purchase is not presented in the Web (decision null)",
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
});
