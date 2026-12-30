"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  animalCount, driveQuiet, driveUntil, fieldCells, fields, finishHarvest,
  finishTurnsUntilHarvest, playMinor, playOccupation, saveReload, setupOccupation, start,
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

  const chosen = cells.slice(0, 1);
  await ctx.reload();
  await page.getByRole("button", {name: "収穫の詳細を指定", exact: true}).click();
  await page.locator("#b165Fields").fill(chosen.join(","));
  const fed = await ctx.uiPost("/api/harvest", () => page.locator("#confirm").click());
  assert.equal(fed.ok, true, fed.text);
  assert.equal(fed.view.harvest?.phase, "breeding", "feeding proceeds after the pre-harvest choice");
  const preview = fed.view.harvest.preview.players[0];
  assert.equal(animalCount(preview, "boar"), boarsBefore + 1,
    "one chosen field yields one wild boar");
  const remaining = cell => preview.farm[cell].tile.Field.remaining;
  assert.equal(remaining(chosen[0]), remaining(cells[1]) - 1,
    "the chosen field lost 1 grain before the field phase");
  const finished = await finishHarvest(ctx.api, fed.view);
  assert.equal(finished.harvest ?? null, null, "the harvest finishes");
  assert.equal(animalCount(finished.public.players[0], "boar"), boarsBefore + 1);
  const loaded = await saveReload(ctx);
  assert.equal(animalCount(loaded.public.players[0], "boar"), boarsBefore + 1,
    "save and reload preserve the boar");
  assert.deepEqual(errors, []);
});

async function openB165WithC029(t) {
  const setup = setupOccupation("E2E_SETUP_B165C029", {food: 20, wood: 8}, [
    {OnPlayPlowField: {fields: 4, adjacent: false, vegetable_only: false}},
    {OnPlaySowCrop: {crop: "grain", max_fields: 1}},
  ]);
  const grainSetup = setupOccupation("E2E_SETUP_GRAIN1", {grain: 1});
  const ctx = await start(t, {
    players: 4,
    cardIds: ["B165", "C029", "E2E_SETUP_B165C029", "E2E_SETUP_GRAIN1"],
    definitions: {E2E_SETUP_B165C029: setup, E2E_SETUP_GRAIN1: grainSetup},
  });
  const {api} = ctx;
  const SAFE = ["fishing", "day_laborer", "reed_bank", "clay_pit", "hollow", "copse",
    "grove", "forest", "traveling_players"];
  const safe = view => {
    const space = SAFE.find(id => view.legal.includes(id));
    return space ? [space, "None"] : null;
  };
  const ready = (view, pred) => view.public.active_player === 0 && !view.decision &&
    !view.harvest && view.public.workers_placed[0] < view.public.work_quota[0] && pred(view);
  let view = ctx.view;

  view = await driveUntil(api, view, v => ready(v, x => x.legal.includes("lessons")), safe, 2000);
  view = await playOccupation(ctx, "E2E_SETUP_GRAIN1");
  assert.ok(view.public.players[0].played_cards.includes("E2E_SETUP_GRAIN1"));

  while (view.public.players[0].supply.wood < 2) {
    view = await driveUntil(api, view, v => ready(v, x => x.legal.includes("forest")), safe, 2000);
    view = await api("/api/play", {space: "forest", detail: "None"});
  }

  view = await driveUntil(api, view, v => ready(v, x => x.legal.includes("lessons")), safe, 2000);
  view = await playOccupation(ctx, "B165");
  assert.ok(view.public.players[0].played_cards.includes("B165"));

  view = await driveUntil(api, view,
    v => ready(v, x => x.public.workers_placed[0] === 0 && x.legal.includes("lessons") &&
      (x.legal.includes("meeting_place") || x.legal.includes("major_improvement"))),
    safe, 2000);
  view = await playOccupation(ctx, "E2E_SETUP_B165C029");
  let owner = view.public.players[0];
  assert.equal(owner.supply.grain, 0, "the setup field consumes the stored grain");
  const cells = fieldCells(owner)
    .filter(cell => owner.farm[cell].tile.Field.crop === "grain");
  assert.equal(cells.length, 1);
  assert.equal(owner.farm[cells[0]].tile.Field.remaining, 3);

  view = await driveUntil(api, view,
    v => ready(v, x => x.public.workers_placed[0] < x.public.work_quota[0] &&
      (x.legal.includes("meeting_place") || x.legal.includes("major_improvement"))),
    safe, 600);
  view = await playMinor(ctx, "C029",
    view.legal.includes("meeting_place") ? "meeting_place" : "major_improvement");
  assert.ok(view.public.players[0].played_cards.includes("C029"));

  for (let step = 0; step < 900; step++) {
    if (view.decision?.source_card === "C029") break;
    if (view.harvest) throw new Error("harvest began without the C029 field-phase decision");
    const filler = safe(view);
    assert.ok(filler, `no filler action at round ${view.public.round}`);
    view = await api("/api/play", {space: filler[0], detail: filler[1] ?? "None"});
  }
  assert.equal(view.decision?.source_card, "C029",
    "the C029 field-phase exchange is offered after the pre-harvest choice");
  assert.deepEqual(view.decision?.b165_fields, cells,
    "the B165 pre-harvest fields are offered before the C029 decision");
  assert.equal(view.public.players[0].supply.grain, 0);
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

async function openB165WithC029LastGrain(t) {
  const setup = setupOccupation("E2E_SETUP_B165LAST", {food: 20, wood: 8}, [
    {OnPlayPlowField: {fields: 4, adjacent: false, vegetable_only: false}},
    {OnPlaySowCrop: {crop: "grain", max_fields: 1}},
  ]);
  const grainSetup = setupOccupation("E2E_SETUP_GRAIN1", {grain: 1});
  const ctx = await start(t, {
    players: 4,
    cardIds: ["B165", "C029", "A071", "E2E_SETUP_B165LAST", "E2E_SETUP_GRAIN1"],
    definitions: {E2E_SETUP_B165LAST: setup, E2E_SETUP_GRAIN1: grainSetup},
  });
  const {api, page} = ctx;
  const SAFE = ["fishing", "day_laborer", "reed_bank", "clay_pit", "hollow", "copse",
    "grove", "forest", "traveling_players"];
  const safe = view => {
    const space = SAFE.find(id => view.legal.includes(id));
    return space ? [space, "None"] : null;
  };
  const ready = (view, pred) => view.public.active_player === 0 && !view.decision &&
    !view.harvest && view.public.workers_placed[0] < view.public.work_quota[0] && pred(view);
  let view = ctx.view;

  view = await driveUntil(api, view, v => ready(v, x => x.legal.includes("lessons")), safe, 2000);
  view = await playOccupation(ctx, "E2E_SETUP_GRAIN1");
  assert.ok(view.public.players[0].played_cards.includes("E2E_SETUP_GRAIN1"));

  while (view.public.players[0].supply.wood < 3) {
    view = await driveUntil(api, view, v => ready(v, x => x.legal.includes("forest")), safe, 2000);
    view = await api("/api/play", {space: "forest", detail: "None"});
  }

  view = await driveUntil(api, view, v => ready(v, x => x.legal.includes("meeting_place")), safe, 2000);
  view = await playMinor(ctx, "A071");
  assert.ok(view.public.players[0].played_cards.includes("A071"));

  view = await driveUntil(api, view, v => ready(v, x => x.legal.includes("lessons")), safe, 2000);
  view = await playOccupation(ctx, "B165");
  assert.ok(view.public.players[0].played_cards.includes("B165"));

  view = await driveUntil(api, view,
    v => ready(v, x => x.public.workers_placed[0] === 0 && x.legal.includes("lessons") &&
      (x.legal.includes("meeting_place") || x.legal.includes("major_improvement"))),
    safe, 2000);
  view = await playOccupation(ctx, "E2E_SETUP_B165LAST");
  let owner = view.public.players[0];
  assert.equal(owner.supply.grain, 0, "the setup field consumes the stored grain");
  const allCells = fieldCells(owner);
  assert.ok(allCells.length >= 4, "four fields are available for the crop moves");
  const sown = allCells.find(cell => owner.farm[cell].tile.Field.crop === "grain");
  assert.ok(sown !== undefined);
  assert.equal(owner.farm[sown].tile.Field.remaining, 3);

  view = await driveUntil(api, view,
    v => v.public.active_player === 0 && !v.decision && !v.harvest &&
      v.public.workers_placed[0] < v.public.work_quota[0],
    safe, 600);
  for (let move = 0; move < 2; move++) {
    await ctx.reload();
    const hints = await page.evaluate(() => state.free_action_hints);
    assert.ok((hints?.crop_moves?.length ?? 0) >= 1, "A071 offers a free crop move");
    await page.locator("#free").click();
    await page.locator("#freeKind").selectOption("crop-move:0");
    const moved = await ctx.uiPost("/api/free", () => page.locator("#confirm").click());
    assert.equal(moved.ok, true, moved.text);
    view = moved.view;
  }
  owner = view.public.players[0];
  const finalCells = fieldCells(owner)
    .filter(cell => owner.farm[cell].tile.Field.crop === "grain");
  assert.equal(finalCells.length, 3, "two moves leave three standing grain fields");
  for (const cell of finalCells) {
    assert.equal(owner.farm[cell].tile.Field.remaining, 1);
  }

  view = await driveUntil(api, view,
    v => ready(v, x => x.public.workers_placed[0] < x.public.work_quota[0] &&
      (x.legal.includes("meeting_place") || x.legal.includes("major_improvement"))),
    safe, 600);
  view = await playMinor(ctx, "C029",
    view.legal.includes("meeting_place") ? "meeting_place" : "major_improvement");
  assert.ok(view.public.players[0].played_cards.includes("C029"));

  for (let step = 0; step < 900; step++) {
    if (view.decision?.source_card === "C029") break;
    if (view.harvest) throw new Error("harvest began without the C029 field-phase decision");
    const action = safe(view);
    assert.ok(action, `no filler action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
  }
  assert.equal(view.decision?.source_card, "C029");
  assert.equal(view.public.players[0].supply.grain, 0);
  assert.equal(view.decision?.b165_fields?.length, 3);
  return {ctx, view, cells: finalCells};
}

test("B165 emptying the last grain field proceeds without the C029 exchange", {
  timeout: 480000,
}, async t => {
  const {ctx, view: offered, cells} = await openB165WithC029LastGrain(t);
  const {errors, page} = ctx;
  const boarsBefore = animalCount(offered.public.players[0], "boar");
  const otherFood = offered.public.players[1].supply.food;
  await ctx.reload();
  for (const cell of cells) {
    await page.locator(`#b165BeforeC098_${cell}`).check();
  }
  const resolved = await ctx.uiPost("/api/decision",
    () => page.locator("#acceptCubeCutter").click());
  assert.equal(resolved.ok, true, resolved.text);
  assert.equal(resolved.view.decision ?? null, null,
    "the unavailable C029 exchange does not error or linger");
  assert.equal(resolved.view.harvest?.phase, "feeding",
    "the harvest continues directly to feeding");
  const preview = resolved.view.harvest.preview.players[0];
  assert.ok(animalCount(preview, "boar") > boarsBefore,
    "the chosen last grain fields still yield their B165 boar");
  assert.equal(preview.bonus_points ?? 0, 0,
    "no C029 points are granted after the grain is gone");
  assert.equal(resolved.view.harvest.preview.players[1].supply.food, otherFood);
  for (const cell of cells) {
    assert.equal(preview.farm[cell].tile.Field?.remaining ?? 0, 0,
      "the chosen last grain fields are emptied before harvest");
  }

  await ctx.reload();
  await page.getByRole("button", {name: "収穫の詳細を指定", exact: true}).click();
  const fed = await ctx.uiPost("/api/harvest", () => page.locator("#confirm").click());
  assert.equal(fed.ok, true, fed.text);
  assert.equal(fed.view.harvest?.phase, "breeding", "feeding proceeds after B165 emptied the fields");
  const finished = await finishHarvest(ctx.api, fed.view);
  assert.equal(finished.harvest ?? null, null, "the harvest finishes");
  const loaded = await saveReload(ctx);
  assert.ok(animalCount(loaded.public.players[0], "boar") > boarsBefore,
    "save and reload keep the B165 boar");
  assert.deepEqual(errors, []);
});
