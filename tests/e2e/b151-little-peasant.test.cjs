"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, playOccupation, quiet, quietExcept, saveReload, setupOccupation, start,
} = require("./support/verify-batch13.cjs");

const SIMPLE_SPACES = [
  "forest", "clay_pit", "reed_bank", "hollow", "fishing", "day_laborer", "grain_seeds",
  "resource_market", "copse", "grove", "sheep_market",
];

test("B151: Little Peasant grants stone and ignores occupied spaces with a 2-room wooden house", {
  timeout: 360000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B151", {food: 30});
  const ctx = await start(t, {
    players: 4,
    cardIds: ["B151", "E2E_SETUP_B151"],
    definitions: {E2E_SETUP_B151: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B151");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quiet);
  const stoneBefore = view.public.players[0].supply.stone;
  view = await playOccupation(ctx, "B151");
  assert.equal(view.public.players[0].supply.stone, stoneBefore + 1, "B151 grants 1 stone on play");
  assert.ok(view.public.players[0].played_cards.includes("B151"));

  const rooms = view.public.players[0].farm.filter(cell => cell.tile === "Room").length;
  assert.equal(rooms, 2, "the house has exactly 2 rooms");
  assert.equal(view.public.players[0].house, "wood", "the house is wooden");

  view = await driveUntil(api, view,
    v => v.public.active_player === 0 && !v.decision && !v.harvest &&
      Object.entries(v.public.space_occupants ?? {}).some(([space, count]) =>
        count >= 1 && space !== "meeting_place" && SIMPLE_SPACES.includes(space) &&
        v.legal.includes(space)),
    quietExcept(), 300);
  const occupied = Object.entries(view.public.space_occupants ?? {})
    .filter(([space, count]) => count >= 1 && space !== "meeting_place" &&
      SIMPLE_SPACES.includes(space) && view.legal.includes(space))
    .map(([space]) => space);
  assert.ok(occupied.length > 0, "a neighbor occupied a space before the owner acted");
  const takenSpace = occupied[0];
  view = await api("/api/play", {space: takenSpace, detail: "None"});
  assert.equal(view.decision, null, "the occupied space stayed usable");
  if (view.harvest) view = await finishHarvest(api, view);

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B151"));
  });
  assert.deepEqual(errors, []);
});
