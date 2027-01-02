"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  animalCount, driveUntil, idle, playOccupation, richSetup, saveReload, start,
} = require("./support/verify-batch22.cjs");

const owner = view => view.public.players[0];

// D166 厩の乳搾り (Stable Milker): building 2 or more stables in the same
// turn additionally grants 1 cattle.
test("D166: building two stables in one turn grants 1 cattle", {
  timeout: 400000,
}, async t => {
  const ctx = await start(t, {
    players: 4,
    cardIds: ["D166", "E2E_SETUP_D166"],
    definitions: {E2E_SETUP_D166: richSetup("E2E_SETUP_D166", {wood: 24})},
  });
  const {api, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && v.hand.includes("E2E_SETUP_D166"),
    idle, 400);
  view = await playOccupation(ctx, "E2E_SETUP_D166");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.hand.includes("D166") && !v.decision && !v.harvest,
    idle, 600);
  view = await playOccupation(ctx, "D166");
  assert.ok(owner(view).played_cards.includes("D166"));

  view = await driveUntil(api, view,
    v => v.legal.includes("farm_expansion") && v.public.active_player === 0 &&
      !v.decision && !v.harvest &&
      (v.detail_hints?.farm_expansion?.stable_cells ?? []).length >= 2,
    idle, 800);
  const cells = view.detail_hints.farm_expansion.stable_cells.slice(0, 2);
  assert.equal(animalCount(owner(view), "cattle"), 0);
  view = await api("/api/play", {
    space: "farm_expansion",
    detail: {Build: {rooms: [], stables: cells}},
  });
  assert.equal(animalCount(owner(view), "cattle"), 1,
    "two stables in one turn grant exactly 1 cattle");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("D166"));
    assert.equal(animalCount(loaded.public.players[0], "cattle"), 1);
  });
  assert.deepEqual(errors, []);
});
