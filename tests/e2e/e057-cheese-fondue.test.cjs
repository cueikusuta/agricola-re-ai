"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  client,
  definitionMap,
  findSeed,
  finishHarvest,
  makeSet,
  openBrowser,
} = require("./optional-choice-helpers.cjs");
const {playMinor, playOccupation, saveReload, setupOccupation} = require("./support/verify.cjs");

const SETUP_ID = "E2E_SETUP_E057";
const QUIET_SPACES = [
  "meeting_place",
  "clay_pit",
  "reed_bank",
  "fishing",
  "day_laborer",
  "forest",
];

const owner = view => view.public.players[0];

function animalCount(player, species) {
  let count = 0;
  for (const pasture of player.pastures || []) {
    if (pasture.animal === species) count += pasture.quantity;
  }
  for (const cell of player.farm || []) {
    if (cell.stable_animal === species) count += 1;
  }
  if (player.pet === species) count += 1;
  for (const holding of player.card_animal_holdings || []) {
    for (const animal of holding.animals || []) {
      if (animal === species) count += 1;
    }
  }
  return count;
}

function quietAction(view, avoid = []) {
  const space = QUIET_SPACES.find(id => !avoid.includes(id) && view.legal.includes(id));
  return space ? [space, "None"] : null;
}

async function driveUntil(api, view, done, avoid = [], maxSteps = 260) {
  let current = view;
  for (let step = 0; step < maxSteps; step++) {
    if (current.harvest) {
      current = await finishHarvest(api, current);
      continue;
    }
    assert.equal(current.decision, null, `unexpected decision ${current.decision?.type} at round ${current.public.round}`);
    if (done(current)) return current;
    assert.equal(current.public.finished, false, `game finished before target state at round ${current.public.round}`);
    const action = quietAction(current, avoid);
    assert.ok(action, `no legal quiet action at round ${current.public.round}`);
    current = await api("/api/play", {space: action[0], detail: action[1]});
  }
  throw new Error(`did not reach target state within ${maxSteps} steps (round ${current.public.round})`);
}

async function assertCanonicalReplay(ctx, expectedView) {
  const {api, page} = ctx;
  const view = expectedView.harvest ? await finishHarvest(api, expectedView) : expectedView;
  assert.equal(view.decision, null);
  const raw = (await api("/api/save", {})).save_text;
  assert.equal(typeof raw, "string");
  const saved = JSON.parse(raw);
  assert.ok(saved.game.log.integrity_hash, "canonical save must include integrity_hash");

  const imported = await page.request.post(new URL("/api/load", page.url()).href, {
    headers: {"content-type": "application/json"},
    data: raw,
  });
  const importedText = await imported.text();
  assert.equal(imported.ok(), true, `canonical /api/load failed: ${importedText.slice(0, 300)}`);
  const restored = JSON.parse(importedText);
  assert.deepEqual(restored.public, view.public, "restored public state must match pre-save state");

  const savedAgain = JSON.parse((await api("/api/save", {})).save_text);
  assert.deepEqual(savedAgain.game.public, saved.game.public);
  assert.equal(savedAgain.game.log.integrity_hash, saved.game.log.integrity_hash);

  const reloaded = await saveReload(page);
  assert.deepEqual(reloaded.view.public, view.public, "browser save/load must preserve state");
  return view;
}

async function startE057(t, gains) {
  const {page, errors} = await openBrowser(t);
  const ui = client(page);
  const ctx = {page, errors, ...ui};
  const defs = await definitionMap(page, 2);
  assert.ok(defs.E057, "real E057 definition must exist in implemented pool");
  assert.equal(defs.E057.kind, "minor_improvement");
  assert.deepEqual(defs.E057.cost, [["clay", 1]]);
  assert.equal(defs.E057.points, 1);

  const setup = setupOccupation(SETUP_ID, gains);
  const cardSet = makeSet([defs.E057, setup], 2);
  const found = await findSeed(ui.api, 2, cardSet, ["E057", SETUP_ID]);
  let view = found.view;

  view = await driveUntil(ui.api, view, v => v.legal.includes("lessons") && v.hand.includes(SETUP_ID));
  view = await playOccupation(ui.api, page, ui, SETUP_ID);
  assert.ok(owner(view).played_cards.includes(SETUP_ID));

  view = await driveUntil(ui.api, view, v => v.legal.includes("meeting_place") && v.hand.includes("E057"));
  const beforePlay = owner(view);
  const pointsBefore = beforePlay.card_points;
  const clayBefore = beforePlay.supply.clay;
  view = await playMinor(ui.api, page, ui, "E057");
  assert.equal(owner(view).supply.clay, clayBefore - 1, "E057 printed cost is 1 clay");
  assert.equal(owner(view).card_points, pointsBefore + 1, "E057 printed points is 1");
  assert.ok(owner(view).played_cards.includes("E057"), "E057 must stay in played_cards");

  // Confirm Japanese card label and effect summary render in the browser UI.
  await ui.reload();
  const helpText = await page.locator("#cardHelpBody").textContent();
  assert.ok(helpText.includes("チーズフォンデュ（E057）"), `missing E057 card label in: ${helpText}`);
  assert.ok(helpText.includes("1つ以上の小麦をパンに焼くたび"), `missing E057 effect text in: ${helpText}`);

  view = await driveUntil(ui.api, view, v => v.legal.includes("major_improvement"));
  const clayBeforeFireplace = owner(view).supply.clay;
  await ui.reload();
  await ui.openSpace("major_improvement");
  await page.locator("#buyKind").selectOption("major");
  await page.locator("#buy").selectOption("fireplace2");
  await page.locator("#baking").fill("");
  const bought = await ui.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(bought.ok, true, bought.text);
  view = bought.view;
  assert.equal(owner(view).supply.clay, clayBeforeFireplace - 2, "Fireplace2 costs 2 clay");
  assert.ok(owner(view).improvements.includes("fireplace2"), "Fireplace2 must be owned");

  return {ctx, view};
}

async function grainUtilizationUi(ctx, {plants = "", baking = ""}) {
  await ctx.reload();
  await ctx.openSpace("grain_utilization");
  const mode = ctx.page.locator("#typedBakingMode");
  if (await mode.count()) {
    assert.equal(await mode.inputValue(), "legacy", "major Fireplace2 defaults grain_utilization to legacy mode");
  }
  await ctx.page.locator("#plants").fill(plants);
  await ctx.page.locator("#baking").fill(baking);
  const res = await ctx.uiPost("/api/play", () => ctx.page.locator("#confirm").click());
  assert.equal(res.ok, true, res.text);
  assert.equal(res.view.decision, null);
  return res.view;
}

async function takeMarketUi(ctx, space, {pet = false, stableCell = null}) {
  await ctx.reload();
  const current = await ctx.page.request.get(new URL("/api/state", ctx.page.url()).href).then(r => r.json());
  const acc = current.public.animal_accumulations?.[space] ?? 0;
  assert.ok(acc >= 1, `${space} must have at least 1 accumulated animal`);
  const kept = (pet ? 1 : 0) + (stableCell !== null ? 1 : 0);
  assert.equal(kept, 1, "test keeps exactly 1 animal from the market");

  await ctx.openSpace(space);
  await ctx.page.locator("#animalPastures").fill("");
  await ctx.page.locator("#animalStables").fill(stableCell !== null ? String(stableCell) : "");
  if (pet) await ctx.page.locator("#pet").check();
  else await ctx.page.locator("#pet").uncheck();
  await ctx.page.locator("#cook").fill("0");
  await ctx.page.locator("#discard").fill(String(acc - kept));
  const res = await ctx.uiPost("/api/play", () => ctx.page.locator("#confirm").click());
  assert.equal(res.ok, true, res.text);
  assert.equal(res.view.decision, null);
  return res.view;
}

// Genuine Web verification of E057 (チーズフォンデュ / Cheese Fondue).
// Uses the real registered E057 definition, explicit resource setup occupation
// within the per-effect 30-unit cap, legal animal markets/stables/fields, real
// browser UI submissions, and canonical save/load replay.
test("E057 Cheese Fondue: genuine Web baking bonuses, zero-grain negative, and replay", {
  timeout: 300000,
}, async t => {
  await t.test("no livestock, zero-grain sow-only, sheep multi-grain once, and sheep+cattle once", async () => {
    const {ctx, view: initial} = await startE057(t, {wood: 4, clay: 3, grain: 6, food: 24});
    let view = initial;
    try {
      // 1. No sheep or cattle: baking 1 grain on Fireplace2 gives only +2 food (no E057 bonus).
      view = await driveUntil(ctx.api, view, v => v.legal.includes("grain_utilization"));
      assert.equal(animalCount(owner(view), "sheep"), 0);
      assert.equal(animalCount(owner(view), "cattle"), 0);
      const beforeNone = owner(view).supply;
      view = await grainUtilizationUi(ctx, {baking: "fireplace2:1"});
      assert.equal(owner(view).supply.grain, beforeNone.grain - 1);
      assert.equal(owner(view).supply.food, beforeNone.food + 2, "no sheep/cattle -> +0 E057 bonus");

      // 2. Plow 1 empty field and acquire 1 real sheep as pet.
      view = await driveUntil(ctx.api, view, v =>
        v.legal.includes("farmland") && (v.detail_hints?.farmland?.plow_cells?.length ?? 0) > 0);
      const fieldCell = view.detail_hints.farmland.plow_cells[0];
      await ctx.reload();
      await ctx.openSpace("farmland");
      await ctx.page.locator("#cell").fill(String(fieldCell));
      const plowed = await ctx.uiPost("/api/play", () => ctx.page.locator("#confirm").click());
      assert.equal(plowed.ok, true, plowed.text);
      view = plowed.view;

      view = await driveUntil(ctx.api, view, v =>
        v.legal.includes("sheep_market") && (v.public.animal_accumulations?.sheep_market ?? 0) >= 1);
      view = await takeMarketUi(ctx, "sheep_market", {pet: true});
      assert.equal(animalCount(owner(view), "sheep"), 1);
      assert.equal(animalCount(owner(view), "cattle"), 0);

      // 3. Zero-grain sow-only while keeping 1 sheep: must NOT trigger E057.
      view = await driveUntil(ctx.api, view, v => v.legal.includes("grain_utilization"));
      const beforeSowOnly = owner(view).supply;
      view = await grainUtilizationUi(ctx, {plants: `${fieldCell}:grain`, baking: ""});
      assert.equal(owner(view).supply.grain, beforeSowOnly.grain - 1, "1 grain sown");
      assert.equal(owner(view).supply.food, beforeSowOnly.food, "sowing without baking triggers 0 E057 food");

      // 4. Multi-grain bake (2 grain on Fireplace2) with 1 sheep, 0 cattle: +4 base + 1 E057 (once per action).
      view = await driveUntil(ctx.api, view, v => v.legal.includes("grain_utilization"));
      const beforeSheepBake = owner(view).supply;
      view = await grainUtilizationUi(ctx, {baking: "fireplace2:2"});
      assert.equal(owner(view).supply.grain, beforeSheepBake.grain - 2);
      assert.equal(owner(view).supply.food, beforeSheepBake.food + 5, "2 grain -> 4 base + 1 sheep bonus once");

      // 5. Build 1 unfenced stable and acquire 1 real cattle so both sheep and cattle are owned.
      view = await driveUntil(ctx.api, view, v =>
        v.legal.includes("farm_expansion") && (v.detail_hints?.farm_expansion?.stable_cells?.length ?? 0) > 0);
      const stableCell = view.detail_hints.farm_expansion.stable_cells[0];
      await ctx.reload();
      await ctx.openSpace("farm_expansion");
      await ctx.page.locator("#rooms").fill("");
      await ctx.page.locator("#stables").fill(String(stableCell));
      const built = await ctx.uiPost("/api/play", () => ctx.page.locator("#confirm").click());
      assert.equal(built.ok, true, built.text);
      view = built.view;
      assert.equal(owner(view).farm[stableCell].stable, true, "stable must be built");

      view = await driveUntil(ctx.api, view, v =>
        v.legal.includes("cattle_market") && (v.public.animal_accumulations?.cattle_market ?? 0) >= 1);
      view = await takeMarketUi(ctx, "cattle_market", {stableCell});
      assert.equal(animalCount(owner(view), "sheep"), 1);
      assert.equal(animalCount(owner(view), "cattle"), 1);

      // 6. Both sheep and cattle with 2 grain baked: +4 base + 2 E057 (once per action, not +8).
      view = await driveUntil(ctx.api, view, v => v.legal.includes("grain_utilization"));
      const beforeBoth = owner(view).supply;
      view = await grainUtilizationUi(ctx, {baking: "fireplace2:2"});
      assert.equal(owner(view).supply.grain, beforeBoth.grain - 2);
      assert.equal(owner(view).supply.food, beforeBoth.food + 6, "2 grain -> 4 base + 1 sheep + 1 cattle once");

      await assertCanonicalReplay(ctx, view);
      assert.deepEqual(ctx.errors, []);
    } finally {
      await ctx.page.close();
    }
  });

  await t.test("cattle only (0 sheep, 1 cattle) adds +1 food and replays canonically", async () => {
    const {ctx, view: initial} = await startE057(t, {clay: 3, grain: 2, food: 24});
    let view = initial;
    try {
      view = await driveUntil(ctx.api, view, v =>
        v.legal.includes("cattle_market") && (v.public.animal_accumulations?.cattle_market ?? 0) >= 1);
      view = await takeMarketUi(ctx, "cattle_market", {pet: true});
      assert.equal(animalCount(owner(view), "sheep"), 0);
      assert.equal(animalCount(owner(view), "cattle"), 1);

      view = await driveUntil(ctx.api, view, v => v.legal.includes("grain_utilization"));
      const before = owner(view).supply;
      view = await grainUtilizationUi(ctx, {baking: "fireplace2:1"});
      assert.equal(owner(view).supply.grain, before.grain - 1);
      assert.equal(owner(view).supply.food, before.food + 3, "1 grain -> 2 base + 1 cattle bonus");

      await assertCanonicalReplay(ctx, view);
      assert.deepEqual(ctx.errors, []);
    } finally {
      await ctx.page.close();
    }
  });
});
