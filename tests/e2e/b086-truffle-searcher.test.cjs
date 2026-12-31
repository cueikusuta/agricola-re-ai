"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, playOccupation, safe, saveReload, setupOccupation, start,
} = require("./support/verify-batch7.cjs");

test("B086: Truffle Searcher keeps boars up to the number of completed feeding phases", {
  timeout: 300000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B086", {food: 30, wood: 2});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["B086", "E2E_SETUP_B086"],
    definitions: {E2E_SETUP_B086: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B086");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0, safe);
  view = await playOccupation(ctx, "B086", "lessons");
  assert.ok(view.public.players[0].played_cards.includes("B086"));
  let holding = view.public.players[0].card_animal_holdings.find(h => h.card_id === "B086");
  assert.ok(holding, "B086 registers an animal-holding space");
  assert.equal(holding.capacity, "per_feeding_phase");
  assert.deepEqual(holding.animals, [], "no boars are held before a feeding phase");

  const choose = v => {
    const space = ["day_laborer", "fishing", "clay_pit", "reed_bank", "hollow",
      "resource_market", "meeting_place", "copse", "grove"].find(id => v.legal.includes(id));
    return space ? [space, "None"] : null;
  };
  for (let step = 0; step < 300 && !view.harvest && !view.public.finished; step++) {
    if (view.decision) throw new Error(`unexpected decision ${view.decision.type}`);
    const action = choose(view);
    assert.ok(action, `no action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: action[1]});
  }
  assert.ok(view.harvest, "the first harvest starts");
  view = await finishHarvest(api, view);
  assert.equal(view.public.players[0].feeding_phases_completed, 1, "one feeding phase is complete");

  view = await driveUntil(api, view,
    v => v.legal.includes("pig_market") && v.public.workers_placed[0] === 0 && !v.decision &&
      (v.public.animal_accumulations?.pig_market ?? 0) > 0, safe, 500);
  const pile = view.public.animal_accumulations.pig_market;
  view = await api("/api/play", {
    space: "pig_market",
    detail: {Animals: {
      animal: "boar", to_pastures: [], to_stables: [], pet: false, cook: 0,
      discard: pile - 1, to_cards: [{card_id: "B086", quantity: 1}],
    }},
  });
  holding = view.public.players[0].card_animal_holdings.find(h => h.card_id === "B086");
  assert.deepEqual(holding.animals, ["boar"], "the boar is kept on B086");

  await saveReload(ctx, loaded => {
    const restored = loaded.public.players[0].card_animal_holdings.find(h => h.card_id === "B086");
    assert.ok(restored);
    assert.deepEqual(restored.animals, ["boar"]);
    assert.equal(restored.capacity, "per_feeding_phase");
  });
  assert.deepEqual(errors, []);
});
