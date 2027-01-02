"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  confirmHarvestUi, driveUntil, finishHarvest, openHarvestEditor, playMinor, playOccupation,
  saveReload, setupOccupation, start,
} = require("./support/verify-batch15.cjs");

const NEUTRAL = ["forest", "clay_pit", "reed_bank", "copse", "grove", "hollow"];

function neutralPick(v) {
  const space = NEUTRAL.find(id => v.legal.includes(id));
  return space ? [space, "None"] : null;
}

test("C062: Cooking Hearth Extension doubles one cooking conversion per cooking improvement at harvest", {
  timeout: 240000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C062", {clay: 6, vegetable: 1});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C062", "E2E_SETUP_C062"],
    definitions: {E2E_SETUP_C062: setup},
  });
  const {api, errors, page} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C062");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, neutralPick, 400);
  view = await playMinor(ctx, "C062");
  assert.ok(view.public.players[0].played_cards.includes("C062"));

  view = await driveUntil(api, view,
    v => v.legal.includes("major_improvement") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, neutralPick, 400);
  view = await api("/api/play", {
    space: "major_improvement",
    detail: {BuyWithMode: {improvement: "fireplace2", instant_baking: [], mode: "Auto"}},
  });
  assert.ok(view.public.players[0].improvements.includes("fireplace2"));

  view = await driveUntil(api, view,
    v => v.public.active_player === 0 && !v.decision && !v.harvest &&
      v.public.workers_placed[0] === 0, neutralPick, 400);
  const storedFood = view.public.players[0].supply.food;
  if (storedFood > 0) {
    view = await api("/api/free", {action: {DiscardGood: {good: "food", quantity: storedFood}}});
  }
  assert.equal(view.public.players[0].supply.food, 0, "the owner has no stored food before harvest");

  let usingFallback = false;
  for (let step = 0; step < 400; step++) {
    assert.equal(view.decision, null, "no decision interrupts the setup");
    if (view.public.finished) break;
    if (view.harvest) {
      if (view.harvest.phase === "feeding") break;
      view = await finishHarvest(api, view);
      continue;
    }
    let action = neutralPick(view);
    if (!action) {
      usingFallback = true;
      action = ["farmland", {Plow: {cell: view.detail_hints.farmland.plow_cells[0]}}];
    }
    view = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
  }
  assert.equal(view.harvest?.phase, "feeding", "the round-4 feeding phase is reached");
  const preview = view.harvest.preview.players[0];
  assert.equal(preview.supply.food, 0, "no stored food before feeding");
  assert.equal(preview.supply.vegetable, 1, "exactly one vegetable is available");
  assert.equal(preview.family, 2, "two family members need 4 food");

  const editor = await openHarvestEditor(page);
  assert.match(await editor.textContent(), /野菜/);
  const confirmed = await confirmHarvestUi(page);
  assert.equal(confirmed.ok, true,
    "with C062 the single vegetable must double to 4 food; otherwise feeding fails: " + confirmed.text);
  view = confirmed.view;
  view = await finishHarvest(api, view);
  assert.equal(view.public.players[0].supply.vegetable, 0, "the vegetable was cooked");
  assert.equal(view.public.players[0].supply.food, 0, "the doubled 4 food fed both family members");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("C062"));
  });
  assert.deepEqual(errors, []);
});
