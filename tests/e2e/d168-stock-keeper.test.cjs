"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  animalCount, driveUntil, idle, playOccupation, richSetup, saveReload, start,
} = require("./support/verify-batch22.cjs");

const owner = view => view.public.players[0];

// D168 家畜の世話人 (Stock Keeper): the 2nd/3rd/4th stable built grants
// 1 cattle/boar/sheep respectively (non-retroactive).
test("D168: the second stable grants 1 cattle, the first grants nothing", {
  timeout: 500000,
}, async t => {
  const ctx = await start(t, {
    players: 4,
    cardIds: ["D168", "E2E_SETUP_D168"],
    definitions: {E2E_SETUP_D168: richSetup("E2E_SETUP_D168", {wood: 24})},
  });
  const {api, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && v.hand.includes("E2E_SETUP_D168"),
    idle, 400);
  view = await playOccupation(ctx, "E2E_SETUP_D168");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.hand.includes("D168") && !v.decision && !v.harvest,
    idle, 600);
  view = await playOccupation(ctx, "D168");
  assert.ok(owner(view).played_cards.includes("D168"));

  const buildStable = async current => {
    const ready = await driveUntil(api, current,
      v => v.legal.includes("farm_expansion") && v.public.active_player === 0 &&
        !v.decision && !v.harvest &&
        (v.detail_hints?.farm_expansion?.stable_cells ?? []).length >= 1,
      idle, 800);
    const cell = ready.detail_hints.farm_expansion.stable_cells[0];
    return api("/api/play", {
      space: "farm_expansion",
      detail: {Build: {rooms: [], stables: [cell]}},
    });
  };

  view = await buildStable(view);
  assert.equal(animalCount(owner(view), "cattle"), 0, "the first stable grants nothing");
  view = await buildStable(view);
  assert.equal(animalCount(owner(view), "cattle"), 1, "the second stable grants 1 cattle");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("D168"));
    assert.equal(animalCount(loaded.public.players[0], "cattle"), 1);
  });
  assert.deepEqual(errors, []);
});
