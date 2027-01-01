"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, playOccupation, safe, saveReload, setupOccupation, start,
} = require("./support/verify-batch7.cjs");

test("A148: Woolgrower holds sheep on the card up to the number of completed feeding phases", {
  timeout: 300000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A148", {food: 30});
  const ctx = await start(t, {
    players: 4,
    cardIds: ["A148", "E2E_SETUP_A148"],
    definitions: {E2E_SETUP_A148: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A148");
  view = await playOccupation(ctx, "A148", "extra_lessons");
  assert.ok(view.public.players[0].played_cards.includes("A148"));
  let holding = view.public.players[0].card_animal_holdings.find(h => h.card_id === "A148");
  assert.ok(holding, "A148 adds an animal-holding space");
  assert.equal(holding.capacity, "per_feeding_phase");

  for (let step = 0; step < 400 && !view.harvest; step++) {
    if (view.decision) throw new Error(`unexpected decision ${view.decision.type}`);
    const action = safe(view);
    assert.ok(action, `no setup action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: action[1]});
  }
  assert.ok(view.harvest, "reached the first harvest");
  assert.equal(view.public.players[0].feeding_phases_completed, 0, "no feeding phase has completed yet");
  view = await finishHarvest(api, view);
  assert.equal(view.public.players[0].feeding_phases_completed, 1, "one feeding phase is now complete");

  view = await driveUntil(api, view, v => v.legal.includes("sheep_market") &&
    (v.public.animal_accumulations?.sheep_market ?? 0) > 0, safe);
  const sheep = view.public.animal_accumulations.sheep_market;
  view = await api("/api/play", {
    space: "sheep_market",
    detail: {Animals: {animal: "sheep", to_pastures: [], to_stables: [], pet: false, cook: 0, discard: sheep - 1, to_cards: [{card_id: "A148", quantity: 1}]}},
  });
  holding = view.public.players[0].card_animal_holdings.find(h => h.card_id === "A148");
  assert.deepEqual(holding.animals, ["sheep"], "the sheep is kept on A148");
  await saveReload(ctx, loaded => {
    const restored = loaded.public.players[0].card_animal_holdings.find(h => h.card_id === "A148");
    assert.ok(restored);
    assert.deepEqual(restored.animals, ["sheep"]);
    assert.equal(restored.capacity, "per_feeding_phase");
  });
  assert.deepEqual(errors, []);
});
