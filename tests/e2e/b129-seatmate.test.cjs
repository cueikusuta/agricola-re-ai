"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, playOccupation, saveReload, setupOccupation, start,
} = require("./support/verify-batch12.cjs");

function drivePick(v) {
  const space = ["fishing", "day_laborer", "grain_seeds", "meeting_place",
    "reed_bank", "clay_pit", "hollow", "copse", "grove", "forest", "resource_market"]
    .find(id => v.legal.includes(id));
  if (space) return [space, "None"];
  if (v.legal.includes("farmland")) {
    const cell = v.public.players[0].farm.findIndex(cell => cell.tile === "Empty");
    return cell >= 0 ? ["farmland", {Plow: {cell}}] : null;
  }
  return null;
}

test("B129: Seatmate can use the round-13 space even when a neighbor occupies it", {
  timeout: 300000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B129", {food: 30, wood: 30, reed: 12});
  const ctx = await start(t, {
    players: 4,
    cardIds: ["B129", "E2E_SETUP_B129"],
    definitions: {E2E_SETUP_B129: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B129");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, drivePick);
  view = await playOccupation(ctx, "B129");
  assert.ok(view.public.players[0].played_cards.includes("B129"));

  for (let i = 0; i < 3; i++) {
    view = await driveUntil(api, view,
      v => v.legal.includes("farm_expansion") && v.public.workers_placed[0] === 0 &&
        v.public.active_player === 0 && !v.decision && !v.harvest &&
        (v.detail_hints?.farm_expansion?.room_cells ?? []).length > 0, drivePick, 400);
    view = await api("/api/play", {
      space: "farm_expansion",
      detail: {Build: {rooms: [view.detail_hints.farm_expansion.room_cells[0]], stables: []}},
    });
    view = await driveUntil(api, view,
      v => v.legal.includes("family_growth_with_room") && v.public.workers_placed[0] === 0 &&
        v.public.active_player === 0 && !v.decision && !v.harvest, drivePick, 400);
    view = await api("/api/play", {space: "family_growth_with_room", detail: "None"});
  }
  assert.equal(view.public.players[0].family, 5, "the family grew to 5 workers");

  view = await driveUntil(api, view,
    v => v.public.round === 13 && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && !v.harvest, drivePick, 900);
  assert.equal(view.public.revealed[12], "cultivation", "round space 13 is Cultivation");

  const used = new Set();
  let occupiedByNeighbor = false;
  for (let step = 0; step < 5 && !occupiedByNeighbor; step++) {
    const space = ["fishing", "day_laborer", "grain_seeds", "meeting_place",
      "reed_bank", "clay_pit", "hollow", "grove", "forest", "resource_market",
      "western_quarry", "sheep_market", "vegetable_seeds", "cattle_market", "eastern_quarry"]
      .find(id => !used.has(id) && view.legal.includes(id));
    assert.ok(space, `no stall action for step ${step}`);
    used.add(space);
    view = await api("/api/play", {space, detail: "None"});
    assert.equal(view.public.round, 13, "still round 13");
    occupiedByNeighbor = (view.public.space_occupants.cultivation ?? 0) >= 1;
  }
  assert.equal(occupiedByNeighbor, true, "a neighbor occupied Cultivation");
  assert.ok(view.public.workers_placed[0] < 5, "Seatmate owner still has a worker action");
  assert.ok(view.legal.includes("cultivation"),
    "B129 ignores the neighbor's occupation on round space 13");

  const cell = view.public.players[0].farm.findIndex(cell => cell.tile === "Empty");
  view = await api("/api/play", {
    space: "cultivation",
    detail: {Cultivate: {plow: cell, plantings: []}},
  });
  assert.ok(view.public.players[0].farm.some(cell => cell.tile && typeof cell.tile === "object" && cell.tile.Field),
    "the round-13 space was used for Cultivation");

  while (view.harvest) view = await finishHarvest(api, view);
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B129"));
  });
  assert.deepEqual(errors, []);
});
