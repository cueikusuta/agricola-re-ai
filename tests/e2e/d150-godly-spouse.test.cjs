"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playOccupation, richSetup, saveReload, start,
} = require("./support/verify-batch21.cjs");

const owner = view => view.public.players[0];

// D150 信仰深い配偶者 (Devout Spouse): when the owner uses Family Growth as
// the 2nd person placed this round, the 1st person returns home.
test("D150: Family Growth on the second placement returns the first person home", {
  timeout: 400000,
}, async t => {
  const setup = richSetup("E2E_SETUP_D150", {wood: 25});
  const ctx = await start(t, {
    players: 4,
    cardIds: ["D150", "E2E_SETUP_D150"],
    definitions: {E2E_SETUP_D150: setup},
  });
  const {api, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && v.hand.includes("E2E_SETUP_D150"),
    idle, 400);
  view = await playOccupation(ctx, "E2E_SETUP_D150");
  view = await driveUntil(api, view,
    v => v.legal.includes("farm_expansion") && v.public.active_player === 0 &&
      !v.decision && !v.harvest &&
      (v.detail_hints?.farm_expansion?.room_cells ?? []).length > 0,
    idle, 800);
  const roomCell = view.detail_hints.farm_expansion.room_cells[0];
  view = await api("/api/play", {
    space: "farm_expansion",
    detail: {Build: {rooms: [roomCell], stables: []}},
  });
  assert.equal(owner(view).farm.filter(cell => cell.tile === "Room").length, 3);
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.hand.includes("D150") && !v.decision && !v.harvest,
    idle, 800);
  view = await playOccupation(ctx, "D150");
  assert.ok(owner(view).played_cards.includes("D150"));
  view = await driveUntil(api, view,
    v => v.legal.includes("family_growth_with_room") && v.public.active_player === 0 &&
      !v.decision && !v.harvest,
    idle, 800);
  const familyBefore = owner(view).family;
  view = await api("/api/play", {space: "family_growth_with_room", detail: "None"});
  assert.equal(owner(view).family, familyBefore + 1, "the family grows by one");
  assert.equal(view.public.workers_placed[0], 1,
    "the first person returns home, leaving only the second placement counted");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("D150"));
    assert.equal(loaded.public.players[0].family, familyBefore + 1);
    assert.equal(loaded.public.workers_placed[0], 1);
  });
  assert.deepEqual(errors, []);
});
