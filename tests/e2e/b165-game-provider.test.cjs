"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  animalCount, driveQuiet, fieldCells, fields, finishHarvest, finishTurnsUntilHarvest,
  playMinor, playOccupation, saveReload, setupOccupation, start,
} = require("./support/verify-batch14.cjs");

async function openHarvestWithFourGrainFields(t) {
  const setup = setupOccupation("E2E_SETUP_B165", {food: 20, grain: 6}, [
    {OnPlayPlowField: {fields: 4, adjacent: false, vegetable_only: false}},
  ]);
  const ctx = await start(t, {
    players: 4,
    cardIds: ["B165", "E2E_SETUP_B165"],
    definitions: {E2E_SETUP_B165: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B165");
  view = await driveQuiet(ctx, view,
    v => v.public.round >= 2 && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && v.legal.includes("lessons") &&
      !v.decision && !v.harvest);
  view = await playOccupation(ctx, "B165");
  assert.ok(view.public.players[0].played_cards.includes("B165"));

  view = await driveQuiet(ctx, view,
    v => v.public.round >= 3 && v.public.active_player === 0 && !v.decision && !v.harvest &&
      v.public.workers_placed[0] < v.public.work_quota[0] &&
      v.legal.includes("grain_utilization"));
  const cells = fieldCells(view.public.players[0]);
  assert.ok(cells.length >= 4, "four fields stand empty before the sow");
  view = await api("/api/play", {
    space: "grain_utilization",
    detail: {Sow: {plantings: cells.slice(0, 4).map(cell => ({cell, crop: "grain", extra: false})), bake: 0}},
  });
  assert.ok(fields(view.public.players[0]).every(cell => cell.tile.Field.crop === "grain"),
    "four grain fields stand before the harvest");

  return {ctx, view, cells: cells.slice(0, 4)};
}

test("B165: Game Provider pays 1 grain from each chosen field for wild boars before the harvest", {
  timeout: 360000,
}, async t => {
  const {ctx, view: atHarvest, cells} = await openHarvestWithFourGrainFields(t);
  const {errors, page} = ctx;
  const boarsBefore = animalCount(atHarvest.public.players[0], "boar");
  let view = await finishTurnsUntilHarvest(ctx, atHarvest);
  assert.ok(view.harvest, "the harvest begins");
  assert.deepEqual(view.feeding_hints?.b165_grain_fields, cells,
    "the Web offers the printed B165 pre-harvest grain-for-boar choice");
  assert.equal(animalCount(view.harvest.preview.players[0], "boar"), boarsBefore,
    "no boar is granted without the player choosing the exchange");

  const chosen = cells.slice(0, 3);
  await ctx.reload();
  await page.getByRole("button", {name: "収穫の詳細を指定", exact: true}).click();
  await page.locator("#b165Fields").fill(chosen.join(","));
  const fed = await ctx.uiPost("/api/harvest", () => page.locator("#confirm").click());
  assert.equal(fed.ok, true, fed.text);
  assert.equal(fed.view.harvest?.phase, "breeding", "feeding proceeds after the pre-harvest choice");
  const preview = fed.view.harvest.preview.players[0];
  assert.equal(animalCount(preview, "boar"), boarsBefore + 2,
    "three fields yield two wild boars");
  const remaining = cell => preview.farm[cell].tile.Field.remaining;
  assert.equal(remaining(chosen[0]), remaining(cells[3]) - 1,
    "each chosen field lost 1 grain before the field phase");
  const finished = await finishHarvest(ctx.api, fed.view);
  assert.equal(finished.harvest ?? null, null, "the harvest finishes");
  assert.equal(animalCount(finished.public.players[0], "boar"), boarsBefore + 2);
  const loaded = await saveReload(ctx);
  assert.equal(animalCount(loaded.public.players[0], "boar"), boarsBefore + 2,
    "save and reload preserve the boars");
  assert.deepEqual(errors, []);
});

async function openB165WithC029(t, grainFieldCount = 2) {
  const setup = setupOccupation("E2E_SETUP_B165C029", {food: 20, wood: 6}, [
    {OnPlayPlowField: {fields: 4, adjacent: false, vegetable_only: false}},
  ]);
  const ctx = await start(t, {
    players: 2,
    cardIds: ["B165", "C029", "E2E_SETUP_B165C029"],
    definitions: {E2E_SETUP_B165C029: setup},
  });
  const {api} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B165C029");
  view = await driveQuiet(ctx, view,
    v => v.public.active_player === 0 && !v.decision && !v.harvest &&
      v.public.workers_placed[0] + 1 < v.public.work_quota[0] &&
      v.legal.includes("lessons") && v.public.players[0].supply.grain === 0, 400);
  view = await playOccupation(ctx, "B165");
  assert.ok(view.public.players[0].played_cards.includes("B165"));

  view = await driveQuiet(ctx, view,
    v => v.public.active_player === 0 && !v.decision && !v.harvest &&
      v.public.workers_placed[0] + 1 < v.public.work_quota[0] &&
      v.legal.includes("meeting_place") && v.public.players[0].supply.grain === 0, 400);
  view = await playMinor(ctx, "C029");
  assert.ok(view.public.players[0].played_cards.includes("C029"));

  view = await driveQuiet(ctx, view,
    v => v.public.active_player === 0 && !v.decision && !v.harvest &&
      v.public.workers_placed[0] + 1 < v.public.work_quota[0] &&
      v.legal.includes("grain_seeds"), 400);
  view = await api("/api/play", {space: "grain_seeds", detail: "None"});
  assert.ok(view.public.players[0].supply.grain >= 1, "grain is in stock before the harvest");

  view = await driveQuiet(ctx, view,
    v => v.public.active_player === 0 && !v.decision && !v.harvest &&
      v.public.workers_placed[0] + 1 < v.public.work_quota[0] &&
      v.legal.includes("grain_utilization"), 400);
  const cells = fieldCells(view.public.players[0]).slice(0, grainFieldCount);
  view = await api("/api/play", {
    space: "grain_utilization",
    detail: {Sow: {plantings: cells.map(cell => ({cell, crop: "grain", extra: false})), bake: 0}},
  });
  view = await finishTurnsUntilHarvest(ctx, view, 900,
    v => v.harvest || v.decision?.source_card === "C029");
  assert.equal(view.decision?.source_card, "C029",
    "the C029 field-phase exchange is offered after the pre-harvest choice");
  assert.deepEqual(view.decision?.b165_fields, cells,
    "the B165 pre-harvest fields are offered before the C029 decision");
  return {ctx, view, cells};
}

test("B165 and C029 both resolve in harvest order when the exchange is accepted", {
  timeout: 360000,
}, async t => {
  const {ctx, view: offered, cells} = await openB165WithC029(t);
  const {errors, page} = ctx;
  const boarsBefore = animalCount(offered.public.players[0], "boar");
  const otherFood = offered.public.players[1].supply.food;
  await ctx.reload();
  await page.locator(`#b165BeforeC098_${cells[0]}`).check();
  const accepted = await ctx.uiPost("/api/decision",
    () => page.locator("#acceptCubeCutter").click());
  assert.equal(accepted.ok, true, accepted.text);
  assert.equal(accepted.view.decision ?? null, null, "the decision resolves");
  const previewPlayers = accepted.view.harvest?.preview?.players;
  assert.ok(previewPlayers, "the harvest continues to feeding");
  assert.equal(animalCount(previewPlayers[0], "boar"), boarsBefore + 1,
    "the chosen field produced its wild boar first");
  assert.equal(previewPlayers[0].bonus_points ?? 0, 2,
    "the Beer Table pays 1 grain for 2 points");
  assert.equal(previewPlayers[1].supply.food, otherFood + 1,
    "every other player gains 1 food");

  await ctx.reload();
  await page.getByRole("button", {name: "収穫の詳細を指定", exact: true}).click();
  const fed = await ctx.uiPost("/api/harvest", () => page.locator("#confirm").click());
  assert.equal(fed.ok, true, fed.text);
  const finished = await finishHarvest(ctx.api, fed.view);
  assert.equal(finished.public.players[0].bonus_points ?? 0, 2);
  assert.equal(animalCount(finished.public.players[0], "boar"), boarsBefore + 1);
  const loaded = await saveReload(ctx);
  assert.equal(loaded.public.players[0].bonus_points ?? 0, 2);
  assert.equal(animalCount(loaded.public.players[0], "boar"), boarsBefore + 1);
  assert.deepEqual(errors, []);
});

test("B165 stays applied when C029 is declined", {
  timeout: 360000,
}, async t => {
  const {ctx, view: offered, cells} = await openB165WithC029(t);
  const {errors, page} = ctx;
  const boarsBefore = animalCount(offered.public.players[0], "boar");
  const otherFood = offered.public.players[1].supply.food;
  await ctx.reload();
  await page.locator(`#b165BeforeC098_${cells[0]}`).check();
  const declined = await ctx.uiPost("/api/decision",
    () => page.locator("#declineCubeCutter").click());
  assert.equal(declined.ok, true, declined.text);
  assert.equal(declined.view.decision ?? null, null, "declining resolves the decision");
  assert.equal(declined.view.harvest?.phase, "feeding", "the harvest continues to feeding");
  const previewPlayers = declined.view.harvest.preview.players;
  assert.equal(animalCount(previewPlayers[0], "boar"), boarsBefore + 1,
    "the pre-harvest B165 exchange still applies");
  assert.equal(previewPlayers[0].bonus_points ?? 0, 0,
    "declining pays no grain and gains no points");
  assert.equal(previewPlayers[1].supply.food, otherFood,
    "declining gives the other players nothing");

  await ctx.reload();
  await page.getByRole("button", {name: "収穫の詳細を指定", exact: true}).click();
  const fed = await ctx.uiPost("/api/harvest", () => page.locator("#confirm").click());
  assert.equal(fed.ok, true, fed.text);
  assert.equal(fed.view.harvest?.phase, "breeding", "feeding proceeds after declining");
  assert.equal(animalCount(fed.view.harvest.preview.players[0], "boar"), boarsBefore + 1,
    "feeding keeps the B165 boar");
  const finished = await finishHarvest(ctx.api, fed.view);
  assert.equal(finished.harvest ?? null, null, "the harvest finishes");
  assert.equal(finished.public.players[0].bonus_points ?? 0, 0);
  assert.equal(animalCount(finished.public.players[0], "boar"), boarsBefore + 1);
  const loaded = await saveReload(ctx);
  assert.equal(loaded.public.players[0].bonus_points ?? 0, 0);
  assert.equal(animalCount(loaded.public.players[0], "boar"), boarsBefore + 1,
    "save and reload keep the boar after declining C029");
  assert.deepEqual(errors, []);
});

test("B165 emptying the last grain field proceeds without the C029 exchange", {
  timeout: 360000,
}, async t => {
  const {ctx, view: offered, cells} = await openB165WithC029(t, 1);
  const {errors, page} = ctx;
  const boarsBefore = animalCount(offered.public.players[0], "boar");
  const otherFood = offered.public.players[1].supply.food;
  await ctx.reload();
  await page.locator(`#b165BeforeC098_${cells[0]}`).check();
  const resolved = await ctx.uiPost("/api/decision",
    () => page.locator("#acceptCubeCutter").click());
  assert.equal(resolved.ok, true, resolved.text);
  assert.equal(resolved.view.decision ?? null, null,
    "the unavailable C029 exchange does not error or linger");
  assert.equal(resolved.view.harvest?.phase, "feeding",
    "the harvest continues directly to feeding");
  const preview = resolved.view.harvest.preview.players[0];
  assert.equal(animalCount(preview, "boar"), boarsBefore + 1,
    "the chosen last grain field still yields its B165 boar");
  assert.equal(preview.bonus_points ?? 0, 0,
    "no C029 points are granted after the grain is gone");
  assert.equal(resolved.view.harvest.preview.players[1].supply.food, otherFood);

  await ctx.reload();
  await page.getByRole("button", {name: "収穫の詳細を指定", exact: true}).click();
  const fed = await ctx.uiPost("/api/harvest", () => page.locator("#confirm").click());
  assert.equal(fed.ok, true, fed.text);
  assert.equal(fed.view.harvest?.phase, "breeding", "feeding proceeds after B165 emptied the field");
  const finished = await finishHarvest(ctx.api, fed.view);
  assert.equal(finished.harvest ?? null, null, "the harvest finishes");
  const loaded = await saveReload(ctx);
  assert.equal(animalCount(loaded.public.players[0], "boar"), boarsBefore + 1,
    "save and reload keep the B165 boar");
  assert.deepEqual(errors, []);
});
