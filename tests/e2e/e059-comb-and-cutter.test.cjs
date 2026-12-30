"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  client,
  definitionMap,
  finishHarvest,
  makeSet,
  openBrowser,
} = require("./optional-choice-helpers.cjs");
const {playMinor, playOccupation, saveReload, setupOccupation} = require("./support/verify.cjs");

const SETUP_ID = "E2E_SETUP_E059";
const QUIET_SPACES = [
  "meeting_place",
  "clay_pit",
  "forest",
  "reed_bank",
  "fishing",
  "grain_seeds",
  "vegetable_seeds",
  "western_quarry",
  "eastern_quarry",
];
const NON_MARKET_SPACES = [...QUIET_SPACES, "day_laborer"];

const owner = view => view.public.players[0];
const marketSheep = view => view.public.animal_accumulations?.sheep_market ?? 0;

function quietAction(view, pool = QUIET_SPACES) {
  const space = pool.find(id => view.legal.includes(id));
  return space ? [space, "None"] : null;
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

async function dayLaborerUi(ctx) {
  await ctx.reload();
  await ctx.openSpace("day_laborer");
  const res = await ctx.uiPost("/api/play", () => ctx.page.locator("#confirm").click());
  assert.equal(res.ok, true, res.text);
  assert.equal(res.view.decision, null);
  return res.view;
}

async function takeSheepUi(ctx, {pet = false}) {
  await ctx.reload();
  const current = await ctx.page.request.get(new URL("/api/state", ctx.page.url()).href).then(r => r.json());
  const acc = marketSheep(current);
  assert.ok(acc >= 1, "sheep_market must have at least 1 sheep");
  const kept = pet ? 1 : 0;

  await ctx.openSpace("sheep_market");
  await ctx.page.locator("#animalPastures").fill("");
  await ctx.page.locator("#animalStables").fill("");
  if (pet) await ctx.page.locator("#pet").check();
  else await ctx.page.locator("#pet").uncheck();
  await ctx.page.locator("#cook").fill("0");
  await ctx.page.locator("#discard").fill(String(acc - kept));
  const res = await ctx.uiPost("/api/play", () => ctx.page.locator("#confirm").click());
  assert.equal(res.ok, true, res.text);
  assert.equal(res.view.decision, null);
  return res.view;
}

async function advanceLowSheep(api, view, done, maxSteps = 200) {
  let current = view;
  for (let step = 0; step < maxSteps; step++) {
    if (current.harvest) {
      current = await finishHarvest(api, current);
      continue;
    }
    assert.equal(current.decision, null, `unexpected decision ${current.decision?.type} at round ${current.public.round}`);
    if (done(current)) return current;
    assert.equal(current.public.finished, false, `game finished before target state at round ${current.public.round}`);
    const action = quietAction(current, NON_MARKET_SPACES);
    assert.ok(action, `no legal quiet action at round ${current.public.round}`);
    current = await api("/api/play", {space: action[0], detail: action[1]});
  }
  throw new Error(`did not reach target state within ${maxSteps} steps`);
}

function highSheepStep(view, state) {
  if (!state.setupPlayed && view.legal.includes("lessons") && view.hand.includes(SETUP_ID)) {
    return {kind: "setup", space: "lessons", detail: {PlayOccupation: {card_id: SETUP_ID}}};
  }
  if (state.setupPlayed && !state.cardPlayed && view.legal.includes("meeting_place") && view.hand.includes("E059")) {
    return {kind: "card", space: "meeting_place", detail: {PlayMinor: {card_id: "E059"}}};
  }
  if (state.cardPlayed && !state.hit4 && marketSheep(view) === 4 && view.legal.includes("day_laborer")) {
    return {kind: "dl4", space: "day_laborer", detail: "None"};
  }
  if (state.cardPlayed && state.hit4 && !state.hit5 && marketSheep(view) >= 5 && view.legal.includes("day_laborer")) {
    return {kind: "dl5", space: "day_laborer", detail: "None"};
  }
  const fallback = quietAction(view, QUIET_SPACES) ?? quietAction(view, NON_MARKET_SPACES);
  if (!fallback) return null;
  return {kind: "quiet", space: fallback[0], detail: fallback[1]};
}

async function probeHighSheepSeed(api, cardSet) {
  for (let seed = 1; seed <= 300; seed++) {
    let view = await api("/api/new", {players: 2, seed, budget: 1, card_set: cardSet});
    if (!view.hand.includes("E059") || !view.hand.includes(SETUP_ID)) continue;
    if (!view.public.revealed.includes("sheep_market")) continue;

    const flags = {setupPlayed: false, cardPlayed: false, hit4: false, hit5: false};
    for (let step = 0; step < 60 && !view.public.finished && view.public.round <= 8; step++) {
      if (view.harvest) {
        view = await finishHarvest(api, view);
        continue;
      }
      if (view.decision) break;
      const move = highSheepStep(view, flags);
      if (!move) break;
      view = await api("/api/play", {space: move.space, detail: move.detail});
      if (move.kind === "setup") flags.setupPlayed = true;
      else if (move.kind === "card") flags.cardPlayed = true;
      else if (move.kind === "dl4") flags.hit4 = true;
      else if (move.kind === "dl5") flags.hit5 = true;
      if (flags.hit4 && flags.hit5) return seed;
    }
  }
  throw new Error("no real seed within 1..300 reached both 4 and 5+ sheep on Sheep Market with E059 played");
}

// Genuine Web verification of E059 (刃付き櫛 / Comb and Cutter).
// Uses the real registered E059 definition, explicit resource setup occupation
// within the per-effect 30-unit cap, legal Day Laborer / Sheep Market UI
// submissions, and canonical save/load replay.
test("E059 Comb and Cutter: genuine Web Day Laborer bonus, farm-sheep exclusion, cap 4, and replay", {
  timeout: 300000,
}, async t => {
  await t.test("unrevealed, 0 sheep + farm sheep, 1 sheep + farm sheep, non-Day-Laborer negative", async () => {
    const {page, errors} = await openBrowser(t);
    const ui = client(page);
    const ctx = {page, errors, ...ui};
    try {
      const defs = await definitionMap(page, 2);
      assert.ok(defs.E059, "real E059 definition must exist in implemented pool");
      assert.equal(defs.E059.kind, "minor_improvement");
      assert.deepEqual(defs.E059.cost, [["wood", 1]]);
      assert.equal(defs.E059.points, 0);

      const setup = setupOccupation(SETUP_ID, {wood: 2, food: 24});
      const cardSet = makeSet([defs.E059, setup], 2);

      let seed = null;
      for (let candidate = 1; candidate <= 200; candidate++) {
        let trial = await ui.api("/api/new", {players: 2, seed: candidate, budget: 1, card_set: cardSet});
        if (
          !trial.hand.includes("E059") ||
          !trial.hand.includes(SETUP_ID) ||
          trial.public.revealed.includes("sheep_market")
        ) {
          continue;
        }
        const flags = {setupPlayed: false, cardPlayed: false};
        for (let step = 0; step < 12 && !trial.public.finished; step++) {
          if (trial.harvest) {
            trial = await finishHarvest(ui.api, trial);
            continue;
          }
          if (trial.decision) break;
          if (flags.setupPlayed && flags.cardPlayed) {
            if (!trial.public.revealed.includes("sheep_market") && trial.legal.includes("day_laborer")) {
              seed = candidate;
            }
            break;
          }
          if (!flags.setupPlayed && trial.legal.includes("lessons")) {
            trial = await ui.api("/api/play", {space: "lessons", detail: {PlayOccupation: {card_id: SETUP_ID}}});
            flags.setupPlayed = true;
          } else if (flags.setupPlayed && !flags.cardPlayed && trial.legal.includes("meeting_place")) {
            trial = await ui.api("/api/play", {space: "meeting_place", detail: {PlayMinor: {card_id: "E059"}}});
            flags.cardPlayed = true;
          } else {
            const action = quietAction(trial, QUIET_SPACES);
            if (!action) break;
            trial = await ui.api("/api/play", {space: action[0], detail: action[1]});
          }
        }
        if (seed !== null) break;
      }
      assert.ok(seed !== null, "must find a real seed with E059 played while Sheep Market is still unrevealed");

      let view = await ui.api("/api/new", {players: 2, seed, budget: 1, card_set: cardSet});
      let setupPlayed = false;
      let cardPlayed = false;
      for (let step = 0; step < 12 && !(setupPlayed && cardPlayed); step++) {
        if (view.harvest) {
          view = await finishHarvest(ui.api, view);
          continue;
        }
        assert.equal(view.decision, null);
        if (!setupPlayed && view.legal.includes("lessons")) {
          view = await playOccupation(ui.api, page, ui, SETUP_ID);
          setupPlayed = true;
        } else if (setupPlayed && !cardPlayed && view.legal.includes("meeting_place")) {
          const beforePlay = owner(view);
          const woodBefore = beforePlay.supply.wood;
          const pointsBefore = beforePlay.card_points;
          view = await playMinor(ui.api, page, ui, "E059");
          assert.equal(owner(view).supply.wood, woodBefore - 1, "E059 printed cost is 1 wood");
          assert.equal(owner(view).card_points, pointsBefore, "E059 printed points is 0");
          assert.ok(owner(view).played_cards.includes("E059"), "E059 must stay in played_cards");
          cardPlayed = true;
        } else {
          const action = quietAction(view, QUIET_SPACES);
          assert.ok(action, `no quiet action at round ${view.public.round}`);
          view = await ui.api("/api/play", {space: action[0], detail: action[1]});
        }
      }
      assert.equal(setupPlayed, true);
      assert.equal(cardPlayed, true);
      if (view.harvest) {
        view = await finishHarvest(ui.api, view);
      }

      // 1. Sheep Market unrevealed: Day Laborer gives base +2 food only.
      assert.equal(view.public.revealed.includes("sheep_market"), false);
      assert.equal(view.legal.includes("day_laborer"), true);
      const beforeUnrevealed = owner(view).supply.food;
      view = await dayLaborerUi(ctx);
      assert.equal(owner(view).supply.food, beforeUnrevealed + 2, "unrevealed Sheep Market -> +0 bonus");

      // 2. Empty Sheep Market while keeping 1 real pet sheep: Day Laborer gives +2 food only.
      let sawZero = false;
      for (let guard = 0; guard < 120 && !sawZero; guard++) {
        if (view.harvest) {
          view = await finishHarvest(ui.api, view);
          continue;
        }
        assert.equal(view.decision, null);
        assert.equal(view.public.finished, false, "game finished before testing 0 sheep on Sheep Market");
        if (
          view.public.revealed.includes("sheep_market") &&
          marketSheep(view) === 0 &&
          owner(view).pet === "sheep" &&
          view.legal.includes("day_laborer")
        ) {
          const beforeZero = owner(view).supply.food;
          view = await dayLaborerUi(ctx);
          assert.equal(owner(view).supply.food, beforeZero + 2, "0 on Sheep Market ignores farm sheep -> +0 bonus");
          sawZero = true;
          break;
        }
        if (
          view.public.revealed.includes("sheep_market") &&
          marketSheep(view) >= 1 &&
          view.public.workers_placed[0] === 0 &&
          view.legal.includes("sheep_market") &&
          view.legal.includes("day_laborer")
        ) {
          view = await takeSheepUi(ctx, {pet: owner(view).pet !== "sheep"});
          assert.equal(marketSheep(view), 0, "Sheep Market must be empty after taking all sheep");
          assert.equal(owner(view).pet, "sheep", "owner keeps 1 real sheep on farm");
          continue;
        }
        const action = quietAction(view, QUIET_SPACES) ?? quietAction(view, NON_MARKET_SPACES);
        assert.ok(action, `no quiet action at round ${view.public.round}`);
        view = await ui.api("/api/play", {space: action[0], detail: action[1]});
      }
      assert.equal(sawZero, true, "must verify 0 sheep on Sheep Market with farm sheep held");

      // 3. Wait for Sheep Market to hold exactly 1 sheep while owner still keeps the farm pet sheep.
      let sawOne = false;
      for (let guard = 0; guard < 120 && !sawOne; guard++) {
        if (view.harvest) {
          view = await finishHarvest(ui.api, view);
          continue;
        }
        assert.equal(view.decision, null);
        assert.equal(view.public.finished, false, "game finished before testing 1 sheep on Sheep Market");
        assert.equal(owner(view).pet, "sheep", "owner must keep the farm sheep");

        if (marketSheep(view) === 1 && view.legal.includes("day_laborer")) {
          const beforeOne = owner(view).supply.food;
          view = await dayLaborerUi(ctx);
          assert.equal(owner(view).supply.food, beforeOne + 3, "1 sheep on Sheep Market (ignoring farm sheep) -> 2 + 1 food");
          sawOne = true;
          break;
        }
        if (marketSheep(view) >= 2 && view.legal.includes("sheep_market")) {
          view = await takeSheepUi(ctx, {pet: false});
          continue;
        }
        const action = quietAction(view, QUIET_SPACES) ?? quietAction(view, NON_MARKET_SPACES);
        assert.ok(action, `no quiet action at round ${view.public.round}`);
        view = await ui.api("/api/play", {space: action[0], detail: action[1]});
      }
      assert.equal(sawOne, true, "must verify 1 sheep on Sheep Market with farm sheep held");

      // 4. Negative: non-Day-Laborer space (clay_pit) with >=1 sheep on Sheep Market grants +0 food.
      view = await advanceLowSheep(ui.api, view, v => marketSheep(v) >= 1 && v.legal.includes("clay_pit"));
      const beforeOther = owner(view).supply.food;
      await ui.reload();
      await ui.openSpace("clay_pit");
      const other = await ui.uiPost("/api/play", () => page.locator("#confirm").click());
      assert.equal(other.ok, true, other.text);
      view = other.view;
      assert.equal(owner(view).supply.food, beforeOther, "Clay Pit must not trigger E059 bonus");

      await assertCanonicalReplay(ctx, view);
      assert.deepEqual(errors, []);
    } finally {
      await page.close();
    }
  });

  await t.test("4 sheep gives +4 bonus and 5+ sheep caps at +4 bonus with canonical replay", async () => {
    const {page, errors} = await openBrowser(t);
    const ui = client(page);
    const ctx = {page, errors, ...ui};
    try {
      const defs = await definitionMap(page, 2);
      const setup = setupOccupation(SETUP_ID, {wood: 2, food: 24});
      const cardSet = makeSet([defs.E059, setup], 2);
      const seed = await probeHighSheepSeed(ui.api, cardSet);

      let view = await ui.api("/api/new", {players: 2, seed, budget: 1, card_set: cardSet});
      const flags = {setupPlayed: false, cardPlayed: false, hit4: false, hit5: false};
      let checked4 = false;
      let checked5 = false;

      for (let step = 0; step < 60 && !(checked4 && checked5); step++) {
        if (view.harvest) {
          view = await finishHarvest(ui.api, view);
          continue;
        }
        assert.equal(view.decision, null);
        assert.equal(view.public.finished, false, `seed ${seed} finished before checking 4 and 5+ sheep`);
        const move = highSheepStep(view, flags);
        assert.ok(move, `seed ${seed} had no legal move at round ${view.public.round}`);

        if (move.kind === "setup") {
          view = await playOccupation(ui.api, page, ui, SETUP_ID);
          flags.setupPlayed = true;
        } else if (move.kind === "card") {
          view = await playMinor(ui.api, page, ui, "E059");
          flags.cardPlayed = true;
        } else if (move.kind === "dl4") {
          assert.equal(marketSheep(view), 4);
          const before = owner(view).supply.food;
          view = await dayLaborerUi(ctx);
          assert.equal(owner(view).supply.food, before + 6, "4 sheep on Sheep Market -> 2 base + 4 bonus");
          flags.hit4 = true;
          checked4 = true;
        } else if (move.kind === "dl5") {
          const standing = marketSheep(view);
          assert.ok(standing >= 5, `expected >=5 sheep on Sheep Market, got ${standing}`);
          const before = owner(view).supply.food;
          view = await dayLaborerUi(ctx);
          assert.equal(owner(view).supply.food, before + 6, `${standing} sheep on Sheep Market caps bonus at 4 (total +6)`);
          flags.hit5 = true;
          checked5 = true;
        } else {
          view = await ui.api("/api/play", {space: move.space, detail: move.detail});
        }
      }

      assert.equal(checked4, true, "must verify 4 sheep on Sheep Market via UI");
      assert.equal(checked5, true, "must verify 5+ sheep cap on Sheep Market via UI");
      await assertCanonicalReplay(ctx, view);
      assert.deepEqual(errors, []);
    } finally {
      await page.close();
    }
  });
});
