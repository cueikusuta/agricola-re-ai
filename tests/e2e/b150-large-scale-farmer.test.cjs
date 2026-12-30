"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, quiet, saveReload, setupOccupation, start,
} = require("./support/verify-batch13.cjs");

test("B150: Large-Scale Farmer moves the same worker to Major Improvement and then builds two rooms on Farm Expansion", {
  timeout: 360000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B150", {food: 25, wood: 14, reed: 6, clay: 2});
  const ctx = await start(t, {
    players: 4,
    cardIds: ["B150", "E2E_SETUP_B150"],
    definitions: {E2E_SETUP_B150: setup},
  });
  const {api, errors, page} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B150");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quiet);
  view = await playOccupation(ctx, "B150");
  assert.ok(view.public.players[0].played_cards.includes("B150"));
  view = await driveUntil(api, view,
    v => v.legal.includes("major_improvement") && v.legal.includes("farm_expansion") &&
      v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quiet, 400);
  const workersBefore = view.public.workers_placed[0];
  view = await api("/api/play", {
    space: "major_improvement",
    detail: {Buy: {improvement: "fireplace2", instant_bake: 0}},
  });
  assert.equal(view.decision?.type, "b150_move_to_other", "B150 offers moving to Farm Expansion");
  assert.equal(view.decision?.source_card, "B150");
  assert.equal(view.decision?.other_space, "farm_expansion");
  const before = view.public.players[0];
  const roomsBefore = before.farm.filter(cell => cell.tile === "Room").length;
  assert.equal(roomsBefore, 2, "the starting farm has two rooms");

  await ctx.reload();
  await page.locator('.b150Room[value="1"]').check();
  await page.locator('.b150Room[value="2"]').check();
  const accepted = await ctx.uiPost("/api/decision", () => page.locator("#b150MoveBuild").click());
  const after = accepted.view.public.players[0];
  assert.equal(after.farm[1].tile, "Room", "the first room grows the farm at cell 1");
  assert.equal(after.farm[2].tile, "Room", "the second room is legal next to the new room");
  assert.equal(after.farm.filter(cell => cell.tile === "Room").length, 4);
  assert.equal(after.supply.food, before.supply.food - 1, "the 1-food move cost is paid");
  assert.equal(accepted.view.public.workers_placed[0], workersBefore + 1,
    "the same worker is committed on the target space");
  const acceptedUsed = accepted.view.public.used_by_player?.[0] ?? [];
  assert.ok(acceptedUsed.includes("farm_expansion"),
    "the moved worker finishes on Farm Expansion");
  assert.ok(!acceptedUsed.includes("major_improvement"),
    "Major Improvement is vacated by the move");
  assert.equal(accepted.view.decision, null, "the B150 follow-up is resolved");
  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.players[0].farm.filter(cell => cell.tile === "Room").length, 4);
    assert.equal(loaded.public.players[0].supply.food, after.supply.food);
  });
  assert.deepEqual(errors, []);
});

test("B150: declining keeps the worker on Major Improvement without paying the move food", {
  timeout: 360000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B150", {food: 25, wood: 14, reed: 6, clay: 2});
  const ctx = await start(t, {
    players: 4,
    cardIds: ["B150", "E2E_SETUP_B150"],
    definitions: {E2E_SETUP_B150: setup},
  });
  const {api, errors, page} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B150");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quiet);
  view = await playOccupation(ctx, "B150");
  view = await driveUntil(api, view,
    v => v.legal.includes("major_improvement") && v.legal.includes("farm_expansion") &&
      v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quiet, 400);
  const workersBefore = view.public.workers_placed[0];
  view = await api("/api/play", {
    space: "major_improvement",
    detail: {Buy: {improvement: "fireplace2", instant_bake: 0}},
  });
  assert.equal(view.decision?.type, "b150_move_to_other");
  const before = view.public.players[0];
  const roomsBefore = before.farm.filter(cell => cell.tile === "Room").length;

  await ctx.reload();
  const declined = await ctx.uiPost("/api/decision", () => page.locator("#b150MoveDecline").click());
  const after = declined.view.public.players[0];
  assert.equal(after.farm.filter(cell => cell.tile === "Room").length, roomsBefore);
  assert.equal(after.supply.food, before.supply.food, "declining does not pay the move food");
  assert.equal(declined.view.public.workers_placed[0], workersBefore + 1);
  const declinedUsed = declined.view.public.used_by_player?.[0] ?? [];
  assert.ok(declinedUsed.includes("major_improvement"),
    "declining leaves the worker on Major Improvement");
  assert.ok(!declinedUsed.includes("farm_expansion"),
    "declining does not move the worker to Farm Expansion");
  assert.deepEqual(errors, []);
});
