"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, saveReload, setupOccupation, start, quietPick,
} = require("./support/verify-batch16.cjs");

test("C086: Livestock Feeder grants 1 grain and holds 1 animal per grain in the supply", {
  timeout: 240000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C086", {food: 20});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C086", "E2E_SETUP_C086"],
    definitions: {E2E_SETUP_C086: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "C086");
  let owner = view.public.players[0];
  assert.ok(owner.played_cards.includes("C086"));
  assert.equal(owner.supply.grain, 1, "C086 gives 1 grain on play");
  let holding = owner.card_animal_holdings.find(h => h.card_id === "C086");
  assert.ok(holding, "C086 adds an animal holding space");
  assert.equal(holding.capacity, "per_grain_in_supply");

  view = await driveUntil(api, view,
    v => v.legal.includes("sheep_market") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest &&
      (v.public.animal_accumulations?.sheep_market ?? 0) >= 1, quietPick, 400);
  const sheep = view.public.animal_accumulations.sheep_market;
  view = await api("/api/play", {
    space: "sheep_market",
    detail: {Animals: {
      animal: "sheep", to_pastures: [], to_stables: [], pet: false,
      cook: 0, discard: sheep - 1, to_cards: [{card_id: "C086", quantity: 1}],
    }},
  });
  holding = view.public.players[0].card_animal_holdings.find(h => h.card_id === "C086");
  assert.deepEqual(holding.animals, ["sheep"], "the grain lets C086 hold one sheep");

  await saveReload(ctx, loaded => {
    const restored = loaded.public.players[0].card_animal_holdings.find(h => h.card_id === "C086");
    assert.ok(restored);
    assert.deepEqual(restored.animals, ["sheep"]);
    assert.equal(restored.capacity, "per_grain_in_supply");
  });
  assert.deepEqual(errors, []);
});
