"use strict";

// E004 — 落雷 / Thunderbolt (deck E, minor improvement)
//
// Printed text: cost 0, prerequisite 1 grain field, 0 points.
// Immediately discard all grain from one of your fields; gain 2 wood per
// discarded grain. Do not place this card in front of you; put it into the
// left neighbor's hand.
//
// Note (P2): when a player has 2+ sown grain fields, `apply_e004_lightning_strike`
// auto-selects the highest-grain field (no field-choice UI; `E004.json` records
// `decision_owner: "none"`). `data/bga-card-tests/E004.json` also retains an old
// note on `E004-no-grain-field` that conflicts with the `小麦畑1` prerequisite.
// This test verifies the real registry card with unambiguous single grain field
// plus negative prerequisite rejections (0 fields, empty fields, vegetable only).

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  BASE, finishHarvest, playMinor, playOccupation, readSave, saveReload, setupOccupation, start,
} = require("./support/verify-batch7.cjs");

const PLAY_SPACES = ["meeting_place", "major_improvement"];
const QUIET = [
  "day_laborer", "fishing", "forest", "clay_pit", "reed_bank",
  "grove", "hollow", "copse", "resource_market", "grain_seeds",
];

function fieldCells(player) {
  return player.farm
    .map((cell, index) => ({cell, index}))
    .filter(({cell}) => cell.tile && typeof cell.tile === "object" && cell.tile.Field)
    .map(({index}) => index);
}

async function assertRejectedAtomically(ctx, view, space, reason) {
  assert.equal((view.detail_hints?.[space]?.minors ?? []).includes("E004"), false,
    `E004 must not be hinted legal (${reason})`);
  const before = (await ctx.api("/api/save", {})).save_text;
  const response = await ctx.page.request.post(new URL("/api/play", BASE).href, {
    data: {space, detail: {PlayMinor: {card_id: "E004"}}},
  });
  assert.equal(response.ok(), false, `E004 must be rejected (${reason})`);
  const after = (await ctx.api("/api/save", {})).save_text;
  assert.equal(after, before, `rejected E004 must keep state unchanged (${reason})`);
}

async function stepQuiet(ctx, view) {
  const space = QUIET.find(id => view.legal.includes(id));
  assert.ok(space, `no quiet legal action at round ${view.public.round}`);
  return ctx.api("/api/play", {space, detail: "None"});
}

test("E004: Thunderbolt enforces grain-field prereq, discards all grain for 2 wood each, passes left", {
  timeout: 240000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_E004", {food: 8, grain: 2, vegetable: 1}, [
    {OnPlayPlowField: {fields: 2, adjacent: false, vegetable_only: false}},
  ]);
  const ctx = await start(t, {
    players: 2,
    cardIds: ["E004", "E2E_SETUP_E004"],
    definitions: {E2E_SETUP_E004: setup},
  });
  const {api, errors} = ctx;
  let view = ctx.view;

  // Negative 1: zero fields.
  for (let step = 0; step < 60 && !PLAY_SPACES.some(s => view.legal.includes(s)); step++) {
    if (view.harvest) { view = await finishHarvest(api, view); continue; }
    view = await stepQuiet(ctx, view);
  }
  const noFieldSpace = PLAY_SPACES.find(s => view.legal.includes(s));
  assert.ok(noFieldSpace, "a minor-play space must be reachable with zero fields");
  await assertRejectedAtomically(ctx, view, noFieldSpace, "zero fields");

  // Play setup occupation: grants 2 empty fields, 2 grain, 1 vegetable, 4 food.
  for (let step = 0; step < 60 && !view.legal.includes("lessons"); step++) {
    if (view.harvest) { view = await finishHarvest(api, view); continue; }
    view = await stepQuiet(ctx, view);
  }
  view = await playOccupation(ctx, "E2E_SETUP_E004");
  const cells = fieldCells(view.public.players[0]);
  assert.equal(cells.length, 2, "setup plowed two empty fields");
  const [vegCell, grainCell] = cells;

  // Negative 2: two empty plowed fields (no sown crop).
  for (let step = 0; step < 60 && !PLAY_SPACES.some(s => view.legal.includes(s)); step++) {
    if (view.harvest) { view = await finishHarvest(api, view); continue; }
    view = await stepQuiet(ctx, view);
  }
  const emptyFieldSpace = PLAY_SPACES.find(s => view.legal.includes(s));
  assert.ok(emptyFieldSpace);
  await assertRejectedAtomically(ctx, view, emptyFieldSpace, "empty fields only");

  // Sow vegetable ONLY on vegCell.
  for (let step = 0; step < 120 && !view.legal.includes("grain_utilization"); step++) {
    if (view.harvest) { view = await finishHarvest(api, view); continue; }
    view = await stepQuiet(ctx, view);
  }
  assert.equal(view.legal.includes("grain_utilization"), true, "Grain Utilization must open");
  await ctx.reload();
  await ctx.openSpace("grain_utilization");
  await ctx.page.locator("#plants").fill(`${vegCell}:野菜`);
  const sowedVeg = await ctx.uiPost("/api/play", () => ctx.page.locator("#confirm").click());
  assert.equal(sowedVeg.ok, true, sowedVeg.text);
  view = sowedVeg.view;

  // Negative 3: vegetable field only (no grain field).
  for (let step = 0; step < 60 && !PLAY_SPACES.some(s => view.legal.includes(s)); step++) {
    if (view.harvest) { view = await finishHarvest(api, view); continue; }
    view = await stepQuiet(ctx, view);
  }
  const vegOnlySpace = PLAY_SPACES.find(s => view.legal.includes(s));
  assert.ok(vegOnlySpace);
  assert.equal(view.public.players[0].farm[vegCell].tile.Field.crop, "vegetable");
  await assertRejectedAtomically(ctx, view, vegOnlySpace, "vegetable field only");

  // Sow grain on grainCell via Web UI.
  for (let step = 0; step < 120 && !view.legal.includes("grain_utilization"); step++) {
    if (view.harvest) { view = await finishHarvest(api, view); continue; }
    view = await stepQuiet(ctx, view);
  }
  await ctx.reload();
  await ctx.openSpace("grain_utilization");
  await ctx.page.locator("#plants").fill(`${grainCell}:小麦`);
  const sowedGrain = await ctx.uiPost("/api/play", () => ctx.page.locator("#confirm").click());
  assert.equal(sowedGrain.ok, true, sowedGrain.text);
  view = sowedGrain.view;

  // Advance to a legal minor-play space while grainCell still has grain >= 1.
  for (let step = 0; step < 60; step++) {
    if (view.harvest) { view = await finishHarvest(api, view); continue; }
    if (PLAY_SPACES.some(s => view.legal.includes(s))) break;
    view = await stepQuiet(ctx, view);
  }
  const playSpace = PLAY_SPACES.find(s => view.legal.includes(s));
  assert.ok(playSpace, "a minor-play space must be reachable while grain field is sown");
  assert.equal(view.detail_hints[playSpace].minors.includes("E004"), true,
    `E004 must be offered on ${playSpace} with a sown grain field`);

  const before = view.public.players[0];
  const grainFieldBefore = before.farm[grainCell].tile.Field;
  const vegFieldBefore = before.farm[vegCell].tile.Field;
  const roundBefore = view.public.round;
  assert.equal(grainFieldBefore.crop, "grain");
  assert.ok(grainFieldBefore.remaining >= 1);

  view = await playMinor(ctx, "E004", playSpace);
  const after = view.public.players[0];

  assert.deepEqual(after.farm[grainCell].tile.Field, {crop: null, remaining: 0},
    "E004 discards all grain from the grain field");
  if (view.public.round === roundBefore) {
    assert.deepEqual(after.farm[vegCell].tile.Field, vegFieldBefore,
      "vegetable field must not be touched by E004");
  }
  assert.equal(after.supply.wood, before.supply.wood + 2 * grainFieldBefore.remaining,
    "E004 grants 2 wood per discarded grain");
  assert.equal(after.supply.food, before.supply.food, "E004 costs 0");
  assert.equal(after.played_cards.includes("E004"), false, "E004 is not kept in front of P0");
  assert.equal(view.hand.includes("E004"), false, "E004 leaves P0's hand");

  const save = await readSave(ctx);
  assert.equal(save.game.cards.hands[0].includes("E004"), false);
  assert.equal(save.game.cards.hands[1].includes("E004"), true,
    "E004 passes to left neighbor's hand (seat 1)");

  await saveReload(ctx, loaded => {
    const p = loaded.public.players[0];
    assert.deepEqual(p.farm[grainCell].tile.Field, {crop: null, remaining: 0});
    assert.equal(p.supply.wood, after.supply.wood);
    assert.equal(p.played_cards.includes("E004"), false);
    assert.equal(loaded.hand.includes("E004"), false);
  });
  const reloadedSave = await readSave(ctx);
  assert.equal(reloadedSave.game.cards.hands[1].includes("E004"), true,
    "left neighbor retains E004 after save/reload");
  assert.deepEqual(errors, []);
});
