"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playOccupation, richSetup, saveReload, start,
} = require("./support/verify-batch21.cjs");

const owner = view => view.public.players[0];

// D154 煙突掃除人 (Chimney Sweep): stone-house renovation costs 2 less stone.
test("D154: the stone renovation charges two fewer stone than the room count", {
  timeout: 400000,
}, async t => {
  const setup = richSetup("E2E_SETUP_D154", {wood: 25});
  const ctx = await start(t, {
    players: 4,
    cardIds: ["D154", "E2E_SETUP_D154"],
    definitions: {E2E_SETUP_D154: setup},
  });
  const {api, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && v.hand.includes("E2E_SETUP_D154"),
    idle, 400);
  view = await playOccupation(ctx, "E2E_SETUP_D154");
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
  const rooms = owner(view).farm.filter(cell => cell.tile === "Room").length;
  assert.equal(rooms, 3);
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.hand.includes("D154") && !v.decision && !v.harvest,
    idle, 800);
  view = await playOccupation(ctx, "D154");
  assert.ok(owner(view).played_cards.includes("D154"));
  view = await driveUntil(api, view,
    v => v.legal.includes("house_redevelopment") && v.public.active_player === 0 &&
      !v.decision && !v.harvest,
    idle, 800);
  view = await api("/api/play", {
    space: "house_redevelopment",
    detail: {Renovate: {bonus_improvement: null, instant_bake: 0, pastures: []}},
  });
  assert.equal(owner(view).house, "clay");
  view = await driveUntil(api, view,
    v => v.legal.includes("house_redevelopment") && v.public.active_player === 0 &&
      !v.decision && !v.harvest,
    idle, 800);
  const stoneBefore = owner(view).supply.stone;
  view = await api("/api/play", {
    space: "house_redevelopment",
    detail: {Renovate: {bonus_improvement: null, instant_bake: 0, pastures: []}},
  });
  assert.equal(owner(view).house, "stone");
  assert.equal(stoneBefore - owner(view).supply.stone, Math.max(rooms - 2, 0),
    "D154 reduces the stone renovation cost by 2 stone");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("D154"));
    assert.equal(loaded.public.players[0].house, "stone");
  });
  assert.deepEqual(errors, []);
});
