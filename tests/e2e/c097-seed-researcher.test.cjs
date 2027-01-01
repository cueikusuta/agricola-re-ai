"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, playOccupation, saveReload, setupOccupation, start, quietPick,
} = require("./support/verify-batch17.cjs");

const safeSpaces = ["clay_pit", "reed_bank", "forest", "copse", "grove", "hollow"];

test("C097: Seed Researcher gains 2 food and may play an occupation free when both seed spaces were used", {
  timeout: 300000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C097", {food: 20});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C097", "E2E_SETUP_C097"],
    definitions: {E2E_SETUP_C097: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C097");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest && v.hand.includes("C097"),
    quietPick, 400);
  view = await playOccupation(ctx, "C097");
  assert.ok(view.public.players[0].played_cards.includes("C097"));

  const safe = v => {
    const space = safeSpaces.find(id => v.legal.includes(id));
    return space ? [space, "None"] : null;
  };
  let round = view.public.round;
  let usedGrain = false;
  let usedVegetable = false;
  let foodBeforeSecondSeed = null;
  for (let step = 0; step < 220 && !view.decision && !view.public.finished; step++) {
    if (view.harvest) {
      view = await finishHarvest(api, view);
      continue;
    }
    if (view.public.round !== round) {
      round = view.public.round;
      usedGrain = false;
      usedVegetable = false;
    }
    if (view.public.active_player === 0) {
      if (!usedGrain && view.legal.includes("grain_seeds")) {
        if (usedVegetable) foodBeforeSecondSeed = view.public.players[0].supply.food;
        view = await api("/api/play", {space: "grain_seeds", detail: "None"});
        usedGrain = true;
        continue;
      }
      if (!usedVegetable && view.legal.includes("vegetable_seeds")) {
        if (usedGrain) foodBeforeSecondSeed = view.public.players[0].supply.food;
        view = await api("/api/play", {space: "vegetable_seeds", detail: "None"});
        usedVegetable = true;
        continue;
      }
    }
    const action = safe(view) ?? quietPick(view);
    assert.ok(action, `no safe action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: action[1]});
  }

  assert.ok(foodBeforeSecondSeed !== null, "both Grain Seeds and Vegetable Seeds were used in one round");
  assert.equal(view.decision?.type, "returning_home_decision", "C097 offers its returning-home decision");
  assert.equal(view.decision?.source_card, "C097");
  assert.equal(view.public.players[0].supply.food - foodBeforeSecondSeed, 2,
    "C097 grants 2 food in the returning-home phase");

  const choice = view.decision.options?.[0];
  assert.ok(choice?.card_id, "the free occupation candidates are listed");
  const beforeCards = view.public.players[0].played_cards.slice();
  const resolved = await api("/api/decision", {
    decision_id: view.decision.decision_id, returning_home_response: 0,
  });
  assert.ok(resolved.public.players[0].played_cards.includes(choice.card_id),
    "the chosen occupation is played for free");
  assert.equal(resolved.public.players[0].played_cards.length, beforeCards.length + 1);

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("C097"));
    assert.ok(loaded.public.players[0].played_cards.includes(choice.card_id));
  });
  assert.deepEqual(errors, []);
});
