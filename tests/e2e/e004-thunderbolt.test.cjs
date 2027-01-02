"use strict";

// E004 — 落雷 / Thunderbolt (deck E, minor improvement)
//
// Printed text: cost 0, prerequisite 1 grain field, 0 points.
// Immediately discard all grain from one of your fields; gain 2 wood per
// discarded grain. Do not place this card in front of you; put it into the
// left neighbor's hand.
//
// The owner chooses the field through the real Web decision offer
// (`farmland_plow`, source_card E004). With two sown grain fields the test
// verifies the UI lists both fields (and not the vegetable field), rejects
// invalid answers, discards only the chosen field, grants 2 wood per grain,
// passes the card left, and reloads the save deterministically.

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

test("E004: owner chooses a grain field in the Web UI, discards it for 2 wood per grain, passes left", {
  timeout: 240000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_E004", {food: 8, grain: 2, vegetable: 1}, [
    {OnPlayPlowField: {fields: 3, adjacent: false, vegetable_only: false}},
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

  // Play setup occupation: grants 3 empty fields, 2 grain, 1 vegetable, 8 food.
  for (let step = 0; step < 60 && !view.legal.includes("lessons"); step++) {
    if (view.harvest) { view = await finishHarvest(api, view); continue; }
    view = await stepQuiet(ctx, view);
  }
  view = await playOccupation(ctx, "E2E_SETUP_E004");
  const cells = fieldCells(view.public.players[0]);
  assert.equal(cells.length, 3, "setup plowed three empty fields");
  const [vegCell, grainCellA, grainCellB] = cells;

  // Negative 2: three empty plowed fields (no sown crop).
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

  // Sow grain on BOTH grain fields via Web UI.
  for (let step = 0; step < 160 && !view.legal.includes("grain_utilization"); step++) {
    if (view.harvest) { view = await finishHarvest(api, view); continue; }
    view = await stepQuiet(ctx, view);
  }
  assert.equal(view.legal.includes("grain_utilization"), true, "Grain Utilization must open again");
  await ctx.reload();
  await ctx.openSpace("grain_utilization");
  await ctx.page.locator("#plants").fill(`${grainCellA}:小麦,${grainCellB}:小麦`);
  const sowedGrain = await ctx.uiPost("/api/play", () => ctx.page.locator("#confirm").click());
  assert.equal(sowedGrain.ok, true, sowedGrain.text);
  view = sowedGrain.view;
  assert.equal(view.public.players[0].farm[grainCellA].tile.Field.crop, "grain");
  assert.equal(view.public.players[0].farm[grainCellB].tile.Field.crop, "grain");

  // Advance to a legal minor-play space while both grain fields still hold grain.
  for (let step = 0; step < 60; step++) {
    if (view.harvest) { view = await finishHarvest(api, view); continue; }
    if (PLAY_SPACES.some(s => view.legal.includes(s))) break;
    view = await stepQuiet(ctx, view);
  }
  const playSpace = PLAY_SPACES.find(s => view.legal.includes(s));
  assert.ok(playSpace, "a minor-play space must be reachable while grain fields are sown");
  assert.equal(view.detail_hints[playSpace].minors.includes("E004"), true,
    `E004 must be offered on ${playSpace} with sown grain fields`);
  const before = view.public.players[0];
  const grainABefore = before.farm[grainCellA].tile.Field;
  const grainBBefore = before.farm[grainCellB].tile.Field;
  const vegBefore = before.farm[vegCell].tile.Field;
  assert.equal(grainABefore.crop, "grain");
  assert.equal(grainBBefore.crop, "grain");
  assert.ok(grainABefore.remaining >= 1);
  assert.ok(grainBBefore.remaining >= 1);

  view = await playMinor(ctx, "E004", playSpace);
  const decision = view.decision;
  assert.equal(decision?.type, "farmland_plow", "E004 must pause on the owner's field choice");
  assert.equal(decision.source_card, "E004");
  assert.equal(decision.amount, 1);
  assert.deepEqual(
    [...decision.valid_sites].sort((a, b) => a - b),
    [grainCellA, grainCellB],
    "both sown grain fields are offered; the vegetable field is not",
  );
  const pendingWood = view.public.players[0].supply.wood;
  assert.equal(pendingWood, before.supply.wood, "wood is granted only after choosing");

  // The real Web UI renders the choice and lists both buttons (no decline).
  await ctx.page.waitForFunction(
    id => typeof state !== "undefined" && state?.decision?.decision_id === id && !busy,
    decision.decision_id,
  );
  const notice = await ctx.page.locator("#notice").textContent();
  assert.match(notice, /小麦/);
  assert.match(notice, /木材2/);
  assert.equal(await ctx.page.locator("#actions button", {hasText: "辞退する"}).count(), 0,
    "E004 is mandatory; no decline button");
  assert.equal(await ctx.page.locator("#actions button", {hasText: "この手を取り消す"}).count(), 0,
    "E004 is mandatory; no cancel button");
  for (const cell of [grainCellA, grainCellB]) {
    const button = ctx.page.locator("#actions").getByRole("button", {
      name: `マス${cell}の小麦を破棄`,
      exact: true,
    });
    assert.equal(await button.count(), 1, `UI offers the grain-field button for cell ${cell}`);
  }

  // Invalid answers (stale id, vegetable cell, null/empty, extra field) fail
  // atomically and keep the same pending decision.
  for (const bad of [
    {decision_id: decision.decision_id + 1, cell: grainCellA},
    {decision_id: decision.decision_id, cell: vegCell},
    {decision_id: decision.decision_id, cell: null},
    {decision_id: decision.decision_id, cells: [grainCellA, grainCellB]},
  ]) {
    const response = await ctx.page.request.post(new URL("/api/decision", BASE).href, {data: bad});
    assert.equal(response.ok(), false, `invalid E004 answer must be rejected: ${JSON.stringify(bad)}`);
  }
  await ctx.reload();
  await ctx.page.waitForFunction(
    id => typeof state !== "undefined" && state?.decision?.decision_id === id && !busy,
    decision.decision_id,
  );
  assert.equal((await ctx.page.evaluate(() => state.public.players[0].supply.wood)), pendingWood);
  assert.equal(await ctx.page.evaluate(
    cell => state.public.players[0].farm[cell].tile.Field.crop,
    grainCellB,
  ), "grain");

  // Choose the LAST offered grain field (not the auto-selection default) via a
  // real button click.
  const chosenCell = grainCellB;
  const untouchedCell = grainCellA;
  const chosenBefore = grainBBefore;
  const played = await ctx.uiPost("/api/decision", () =>
    ctx.page.locator("#actions").getByRole("button", {
      name: `マス${chosenCell}の小麦を破棄`,
      exact: true,
    }).click());
  assert.equal(played.ok, true, played.text);
  view = played.view;
  assert.equal(view.decision, null, "the E004 choice is resolved");
  const after = view.public.players[0];
  assert.deepEqual(after.farm[chosenCell].tile.Field, {crop: null, remaining: 0},
    "the chosen grain field becomes empty");
  assert.deepEqual(after.farm[untouchedCell].tile.Field, grainABefore,
    "the unchosen grain field is untouched");
  assert.deepEqual(after.farm[vegCell].tile.Field, vegBefore,
    "the vegetable field is untouched");
  assert.equal(after.supply.wood, pendingWood + 2 * chosenBefore.remaining,
    "E004 grants 2 wood per discarded grain");
  assert.equal(after.supply.food, before.supply.food, "E004 costs 0");
  assert.equal(after.played_cards.includes("E004"), false, "E004 is not kept in front of P0");
  assert.equal(view.hand.includes("E004"), false, "E004 leaves P0's hand");

  // If the play completed the round's last worker, finish the harvest so a
  // save snapshot can be taken; the E004 result above is already settled.
  if (view.harvest) view = await finishHarvest(api, view);
  const settled = view.public.players[0];

  const save = await readSave(ctx);
  assert.equal(save.game.cards.hands[0].includes("E004"), false);
  assert.equal(save.game.cards.hands[1].includes("E004"), true,
    "E004 passes to left neighbor's hand (seat 1)");
  const savedPublic = JSON.stringify(save.game.public);

  await saveReload(ctx, loaded => {
    const p = loaded.public.players[0];
    assert.deepEqual(p.farm[chosenCell].tile.Field, {crop: null, remaining: 0});
    assert.deepEqual(p.farm[untouchedCell].tile.Field, grainABefore);
    assert.equal(p.supply.wood, settled.supply.wood);
    assert.equal(p.played_cards.includes("E004"), false);
    assert.equal(loaded.hand.includes("E004"), false);
  });
  const reloadedSave = await readSave(ctx);
  assert.equal(reloadedSave.game.cards.hands[1].includes("E004"), true,
    "left neighbor retains E004 after save/reload");
  assert.equal(JSON.stringify(reloadedSave.game.public), savedPublic,
    "save/reload reproduces the same public state");
  assert.deepEqual(errors, []);
});
