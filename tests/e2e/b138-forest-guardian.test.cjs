"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, playOccupation, saveReload, setupOccupation, start,
} = require("./support/verify-batch12.cjs");

function quietPick(v) {
  const space = ["fishing", "day_laborer", "grain_seeds", "meeting_place"]
    .find(id => v.legal.includes(id));
  return space ? [space, "None"] : null;
}

function nonFoodPick(v) {
  const space = ["meeting_place", "grain_seeds", "reed_bank", "clay_pit", "hollow", "copse"]
    .find(id => v.legal.includes(id));
  return space ? [space, "None"] : null;
}

test("B138: Forest Guardian gains 2 wood on play and collects 1 food when an opponent uses a wood space with 5+ wood", {
  timeout: 240000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B138", {food: 24});
  const ctx = await start(t, {
    players: 3,
    cardIds: ["B138", "E2E_SETUP_B138"],
    definitions: {E2E_SETUP_B138: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B138");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quietPick, 300);
  const woodBefore = view.public.players[0].supply.wood;
  view = await playOccupation(ctx, "B138");
  assert.ok(view.public.players[0].played_cards.includes("B138"));
  assert.equal(view.public.players[0].supply.wood, woodBefore + 2, "+2 wood on play");

  let taxed = 0;
  let guard = 0;
  while (!view.public.finished && guard++ < 400 && taxed === 0) {
    if (view.decision) break;
    if (view.harvest) { view = await finishHarvest(api, view); continue; }
    const action = nonFoodPick(view) ?? quietPick(view);
    assert.ok(action, `no action at round ${view.public.round}`);
    const roundBefore = view.public.round;
    const foodBefore = view.public.players[0].supply.food;
    const accumBefore = {...(view.public.accumulations ?? {})};
    const previousActions = view.last_actions;
    view = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
    if (view.public.round !== roundBefore || view.harvest) continue;
    const marker = previousActions[0];
    const fresh = [];
    for (const entry of view.last_actions) {
      if (marker && JSON.stringify(entry) === JSON.stringify(marker)) break;
      fresh.push(entry);
    }
    const qualifying = fresh.filter(entry =>
      entry.kind === "work" && entry.player !== 0 &&
      ["forest", "copse", "grove"].includes(entry.space) &&
      (accumBefore[entry.space] ?? 0) >= 5);
    if (qualifying.length > 0) {
      assert.equal(view.public.players[0].supply.food, foodBefore + qualifying.length,
        "B138 collects 1 food from the opponent's 5+ wood space use");
      taxed += qualifying.length;
    }
  }
  assert.ok(taxed >= 1, "an opponent used a 5+ wood space and paid the B138 tax");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B138"));
  });
  assert.deepEqual(errors, []);
});
