"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  animalCount, driveUntil, finishHarvest, playOccupation, saveReload, setupOccupation, start, quietPick,
} = require("./support/verify-batch17.cjs");
const {FEED} = require("./support/verify-batch7.cjs");

const setupWithCrop = {
  id: "E2E_SETUP_C108", kind: "occupation", cost: [], points: 0,
  effects: [
    {OnPlayGain: {good: "food", amount: 3}},
    {OnPlayGain: {good: "wood", amount: 10}},
    {OnPlayGain: {good: "grain", amount: 2}},
    {OnPlayPlowField: {fields: 1, adjacent: false, vegetable_only: false}},
    {OnPlaySowCrop: {crop: "grain", max_fields: 1}},
    {OnPlayBuildStable: {amount: 2, wood_cost: 0, scope: "any_site"}},
    {OnPlayGainAnimal: {animal: "sheep", amount: 2}},
  ],
};

function cropRemaining(view) {
  const field = view.public.players[0].farm.find(cell => cell.tile && cell.tile.Field &&
    cell.tile.Field.crop === "grain");
  return field?.tile.Field.remaining ?? 0;
}

test("C108: Layabout skips the owner's next harvest once (fields, feeding, breeding)", {
  timeout: 300000,
}, async t => {
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C108", "E2E_SETUP_C108"],
    definitions: {E2E_SETUP_C108: setupWithCrop},
  });
  const {api, errors} = ctx;
  let view = await api("/api/play", {
    space: "lessons", detail: {PlayOccupation: {card_id: "E2E_SETUP_C108"}},
  });
  assert.ok(view.public.players[0].played_cards.includes("E2E_SETUP_C108"));
  assert.equal(animalCount(view.public.players[0], "sheep"), 2,
    "the setup leaves a stable sheep breeding pair");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest && v.hand.includes("C108"),
    quietPick, 400);
  view = await playOccupation(ctx, "C108");
  assert.ok(view.public.players[0].played_cards.includes("C108"));
  const standing = cropRemaining(view);
  assert.ok(standing > 0, "a standing grain field is ready for the next harvest");

  let guard = 0;
  while (!view.harvest && !view.public.finished && guard++ < 300) {
    assert.equal(view.decision, null, "no decision interrupts the setup");
    const action = quietPick(view);
    assert.ok(action, `no quiet action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
  }
  assert.ok(view.harvest, "the first harvest arrived");
  const skippedRound = view.public.round;
  const skippedPreview = view.harvest.preview?.players?.[0] ?? view.public.players[0];
  assert.equal(skippedPreview.supply.food, view.public.players[0].supply.food,
    "the skipped harvest preview demands no food");
  let afterSkip = view;
  while (afterSkip.harvest) {
    if (afterSkip.harvest.phase === "feeding") {
      afterSkip = await api("/api/harvest", {feeding: FEED});
    } else if (afterSkip.harvest.phase === "breeding") {
      afterSkip = await api("/api/harvest", {
        breeding: {births: [{species: "sheep", destination: "Pet"}]},
      });
    } else {
      throw new Error(`unexpected harvest phase ${afterSkip.harvest.phase}`);
    }
  }
  assert.equal(afterSkip.public.players[0].supply.food, skippedPreview.supply.food,
    "the skipped harvest costs the owner no food");
  assert.equal(cropRemaining(afterSkip), standing,
    "the field is not harvested during the skipped harvest");
  assert.equal(animalCount(afterSkip.public.players[0], "sheep"), 2,
    "the skipped harvest breeds no sheep");

  let next = afterSkip;
  guard = 0;
  while (!next.harvest && !next.public.finished && guard++ < 500) {
    assert.equal(next.decision, null, "no decision interrupts the setup");
    const action = quietPick(next);
    assert.ok(action, `no quiet action at round ${next.public.round}`);
    next = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
  }
  assert.ok(next.public.round > skippedRound, "reached the next harvest round");
  assert.ok(next.harvest, "the later harvest arrived");
  const afterSecond = await finishHarvest(api, next);
  assert.ok(cropRemaining(afterSecond) < standing,
    "the one-shot skip is consumed and the later harvest takes the field crop");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("C108"));
  });
  assert.deepEqual(errors, []);
});
