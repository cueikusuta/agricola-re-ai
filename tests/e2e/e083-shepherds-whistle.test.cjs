"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  animalCount, driveUntil, finishHarvest, idle, playMinor, playOccupation, richOccupation,
  saveReload, start,
} = require("./support/verify-batch24.cjs");

const owner = view => view.public.players[0];
const FEED = {
  priorities: ["stored_food", "joinery", "pottery", "basketry", "vegetables", "grain", "sheep", "boar", "cattle"],
  preserve_pairs_first: false,
  extra_crafting: [],
};

// E083 牧人の笛 (Shepherd's Whistle): cost 1 wood. At the start of each harvest
// breeding phase, if you have at least 1 unfenced stable without an animal,
// gain 1 sheep.
test("E083: an empty unfenced stable yields 1 sheep at the breeding phase start", {
  timeout: 300000,
}, async t => {
  const ctx = await start(t, {
    players: 2,
    cardIds: ["E083", "E2E_SETUP_E083"],
    definitions: {E2E_SETUP_E083: richOccupation("E2E_SETUP_E083", [], {wood: 16})},
  });
  const {api, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && v.hand.includes("E2E_SETUP_E083"),
    idle, 400);
  view = await playOccupation(ctx, "E2E_SETUP_E083");
  view = await driveUntil(api, view,
    v => v.legal.includes("farm_expansion") && v.public.active_player === 0 &&
      !v.decision && !v.harvest &&
      (v.detail_hints?.farm_expansion?.stable_cells ?? []).length > 0,
    idle, 600);
  const stableCell = view.detail_hints.farm_expansion.stable_cells[0];
  view = await api("/api/play", {
    space: "farm_expansion",
    detail: {Build: {rooms: [], stables: [stableCell]}},
  });
  assert.ok(owner(view).farm[stableCell].stable, "an unfenced stable is built");

  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      !v.decision && !v.harvest && v.hand.includes("E083"),
    idle, 700);
  view = await playMinor(ctx, "E083");
  assert.ok(owner(view).played_cards.includes("E083"));

  for (let step = 0; step < 80 && !view.harvest; step++) {
    if (view.decision) throw new Error(`unexpected decision ${view.decision.type}`);
    const action = idle(view);
    assert.ok(action, `a filler action exists at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: "None"});
  }
  assert.ok(view.harvest, "the harvest was reached");
  let current = view;
  while (current.harvest && current.harvest.phase !== "breeding") {
    current = await api("/api/harvest", {feeding: FEED});
  }
  assert.equal(current.harvest?.phase, "breeding", "the breeding phase preview is reached");
  const after = await finishHarvest(api, current);
  assert.equal(animalCount(owner(after), "sheep"), 1);
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("E083"));
    assert.equal(animalCount(loaded.public.players[0], "sheep"), 1);
  });
  assert.deepEqual(errors, []);
});
