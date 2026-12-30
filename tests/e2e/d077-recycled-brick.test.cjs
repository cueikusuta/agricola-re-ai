"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, filler, playMinor, playOccupation, plainOccupation, setupOccupation, saveReload, start,
} = require("./support/verify-batch20.cjs");

test("D077: Recycled Brick grants 1 clay per newly renovated room when a player builds a stone house", {
  timeout: 420000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_D077", {
    food: 25, wood: 10, clay: 20, reed: 12, stone: 20, grain: 3, vegetable: 2,
  });
  const definitions = {
    E2E_SETUP_D077: setup,
    O1: plainOccupation("O1"),
    O2: plainOccupation("O2"),
  };
  const ctx = await start(t, {
    players: 2,
    cardIds: ["D077", "E2E_SETUP_D077", "O1", "O2"],
    definitions,
  });
  const {api, errors} = ctx;
  const choose = filler(["lessons", "meeting_place", "house_redevelopment"]);
  let view = await playOccupation(ctx, "E2E_SETUP_D077");
  for (const id of ["O1", "O2"]) {
    view = await driveUntil(api, view,
      v => v.legal.includes("lessons") && v.public.active_player === 0 &&
        v.hand.includes(id) && !v.decision && !v.harvest,
      choose, 800);
    view = await playOccupation(ctx, id, "lessons");
  }
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      v.hand.includes("D077") && !v.decision && !v.harvest,
    choose, 800);
  view = await playMinor(ctx, "D077");
  assert.ok(view.public.players[0].played_cards.includes("D077"));
  const renovate = {Renovate: {bonus_improvement: null, instant_bake: 0, pastures: []}};
  view = await driveUntil(api, view,
    v => v.legal.includes("house_redevelopment") && v.public.active_player === 0 &&
      v.public.workers_placed[0] < v.public.work_quota[0] && !v.decision && !v.harvest,
    choose, 800);
  view = await api("/api/play", {space: "house_redevelopment", detail: renovate});
  assert.equal(view.public.players[0].house, "clay", "first renovation reaches the clay house");
  view = await driveUntil(api, view,
    v => v.legal.includes("house_redevelopment") && v.public.active_player === 0 &&
      v.public.workers_placed[0] < v.public.work_quota[0] && !v.decision && !v.harvest &&
      v.public.players[0].house === "clay",
    choose, 900);
  const before = view.public.players[0];
  const rooms = before.farm.filter(cell => cell.tile === "Room" || cell.tile === "RoomStone").length;
  view = await api("/api/play", {space: "house_redevelopment", detail: renovate});
  const after = view.public.players[0];
  assert.equal(after.house, "stone", "second renovation reaches the stone house");
  assert.equal(after.supply.clay - before.supply.clay, rooms,
    "D077 grants 1 clay per newly renovated room");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("D077"));
    assert.equal(loaded.public.players[0].supply.clay, after.supply.clay);
  });
  assert.deepEqual(errors, []);
});
