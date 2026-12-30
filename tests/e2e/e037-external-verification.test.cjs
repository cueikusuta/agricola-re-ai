"use strict";

// E037 牛の頭骨 (Ox Skull) external Web verification.
// Spec: data/bga-card-specs/E037.json (minor improvement, cost 0, prerequisite
// 1 cattle, printed points 0, +1 food on play per Compendium v4.1 /
// docs/rule-decisions.md, +3 bonus points at final scoring if the owner has
// 0 cattle).
// Uses the real E037 definition from preset "implemented" dealt through
// /api/new plus a food-only setup occupation played through the normal Web UI.
// Cattle is acquired genuinely via cattle_market (never injected) and removed
// via the normal DiscardAnimal free action in the E037-normal branch.

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, playMinor, playOccupation, setupOccupation, start,
} = require("./support/verify-batch12.cjs");
const {loadSaveText} = require("./support/verify-batch2.cjs");

const CARD = "E037";
const SETUP = "E2E_SETUP_E037";
const SIMPLE_IDLE = [
  "day_laborer", "fishing", "forest", "clay_pit", "reed_bank",
  "grain_seeds", "vegetable_seeds", "western_quarry", "eastern_quarry",
  "copse", "grove", "hollow", "traveling_players", "resource_market",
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

function chooseIdle(view) {
  const space = SIMPLE_IDLE.find(id => view.legal.includes(id));
  if (space) return [space, "None"];
  if (view.legal.includes("meeting_place")) return ["meeting_place", "None"];
  return null;
}

function chooseHoldingStartPlayer(fromRound) {
  return view => {
    if (view.public.round >= fromRound && view.public.start_player !== 0 &&
        view.legal.includes("meeting_place")) {
      return ["meeting_place", "None"];
    }
    return chooseIdle(view);
  };
}

async function saveText(ctx) {
  const saved = await ctx.api("/api/save", {});
  assert.equal(typeof saved.save_text, "string");
  return saved.save_text;
}

async function saveAndReplay(ctx) {
  const before = await saveText(ctx);
  const loaded = await loadSaveText(ctx, before);
  const after = await saveText(ctx);
  assert.equal(after, before, "save -> reload -> replay must yield byte-identical save_text");
  return loaded;
}

async function rawPost(ctx, route, data) {
  const response = await ctx.page.request.post(new URL(route, ctx.page.url()).href, {
    headers: {"content-type": "application/json"},
    data,
  });
  const text = await response.text();
  return {ok: response.ok(), status: response.status(), text};
}

async function rejectPlayAndKeepSave(ctx, space, detail, label) {
  const before = await saveText(ctx);
  const res = await rawPost(ctx, "/api/play", {space, detail});
  assert.equal(res.ok, false, `${label} must be rejected: ${res.text}`);
  assert.equal(await saveText(ctx), before, `${label} must leave save unchanged`);
}

async function acquireCattlePlayE037(t) {
  const setup = setupOccupation(SETUP, {food: 30});
  const ctx = await start(t, {
    players: 2,
    cardIds: [CARD, SETUP],
    definitions: {[SETUP]: setup},
  });
  const {api, page} = ctx;

  let view = await playOccupation(ctx, SETUP);
  assert.ok(owner(view).played_cards.includes(SETUP));
  assert.equal(animalCount(owner(view), "cattle"), 0);

  // Reject playing E037 with 0 cattle (prerequisite: 1 cattle).
  view = await driveUntil(api, view,
    v => !v.decision && !v.harvest && v.legal.includes("meeting_place"),
    chooseIdle, 200);
  const foodBeforeReject = owner(view).supply.food;
  await rejectPlayAndKeepSave(
    ctx, "meeting_place", {PlayMinor: {card_id: CARD}}, "E037 without cattle",
  );
  const stateRes = await page.request.get(new URL("/api/state", page.url()).href);
  assert.equal(stateRes.ok(), true, "/api/state GET must succeed");
  const afterReject = await stateRes.json();
  assert.equal(afterReject.hand.includes(CARD), true, "rejected E037 remains in hand");
  assert.equal(owner(afterReject).supply.food, foodBeforeReject, "rejected E037 grants no food");

  // Hold start player from round 9 so player 0 gets cattle_market (Stage 4: R10-11).
  view = await driveUntil(api, view,
    v => !v.decision && !v.harvest &&
      v.legal.includes("cattle_market") &&
      (v.public.animal_accumulations?.cattle_market ?? 0) > 0,
    chooseHoldingStartPlayer(9), 400);

  const accumulated = view.public.animal_accumulations.cattle_market;
  assert.ok(accumulated >= 1, "cattle_market must have at least 1 cattle");
  await ctx.reload();
  await ctx.openSpace("cattle_market");
  await page.locator("#pet").check();
  if (accumulated > 1) {
    await page.locator("#discard").fill(String(accumulated - 1));
  }
  const tookCattle = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(tookCattle.ok, true, tookCattle.text);
  view = tookCattle.view;
  assert.equal(owner(view).pet, "cattle", "acquired 1 cattle as house pet via Web UI");
  assert.equal(animalCount(owner(view), "cattle"), 1);

  // Play E037 via meeting_place or major_improvement through the real Web UI.
  view = await driveUntil(api, view,
    v => !v.decision && !v.harvest &&
      (v.legal.includes("meeting_place") || v.legal.includes("major_improvement")),
    chooseIdle, 400);
  const playSpace = view.legal.includes("meeting_place") ? "meeting_place" : "major_improvement";
  const foodBeforePlay = owner(view).supply.food;
  const pointsBeforePlay = owner(view).card_points;
  view = await playMinor(ctx, CARD, playSpace);
  assert.ok(owner(view).played_cards.includes(CARD), "E037 moved to played_cards");
  assert.equal(view.hand.includes(CARD), false, "E037 removed from hand");
  assert.equal(owner(view).supply.food, foodBeforePlay + 1, "E037-on-play-food: +1 food immediately");
  assert.equal(owner(view).card_points, pointsBeforePlay, "E037 printed points remain 0");

  // Reject duplicate play of E037.
  const dupView = await driveUntil(api, view,
    v => !v.decision && !v.harvest && v.legal.includes("meeting_place"),
    chooseIdle, 200);
  await rejectPlayAndKeepSave(
    ctx, "meeting_place", {PlayMinor: {card_id: CARD}}, "duplicate E037 play",
  );
  await saveAndReplay(ctx);
  return {ctx, view: dupView};
}

async function finishToGameEnd(api, view) {
  let current = view;
  for (let step = 0; step < 500; step++) {
    if (current.public.finished) return current;
    if (current.harvest) {
      current = await finishHarvest(api, current);
      continue;
    }
    assert.equal(current.decision, null, `unexpected decision ${current.decision?.type}`);
    const action = chooseIdle(current);
    assert.ok(action, `no legal idle action at round ${current.public.round}`);
    current = await api("/api/play", {space: action[0], detail: action[1]});
  }
  throw new Error("game did not finish within step budget");
}

test("E037: appears in normal implemented pools for 2, 3, and 4 players", {
  timeout: 120000,
}, async t => {
  const ctx = await start(t, {players: 2, cardIds: [CARD]});
  for (const players of [2, 3, 4]) {
    const view = await ctx.api("/api/new", {players, seed: 1, budget: 1, preset: "implemented"});
    const card = view.card_definitions.find(item => item.id === CARD);
    assert.ok(card, `E037 must be present in the ${players}-player implemented pool`);
    assert.equal(card.kind, "minor_improvement");
    assert.deepEqual(card.cost, []);
    assert.equal(card.points, 0);
    assert.deepEqual(card.effects, [
      {Prerequisite: {rule: {minimum_animals: {animal: "cattle", number: 1}}}},
      {OnPlayGain: {good: "food", amount: 1}},
      {EndGameBonus: {rule: "no_cattle"}},
    ]);
  }
  assert.deepEqual(ctx.errors, []);
});

test("E037: 0-cattle rejection, on-play +1 food, duplicate rejection, and 0 bonus when cattle kept", {
  timeout: 300000,
}, async t => {
  const {ctx, view: startView} = await acquireCattlePlayE037(t);
  const finished = await finishToGameEnd(ctx.api, startView);
  assert.equal(animalCount(owner(finished), "cattle"), 1, "cattle kept through end scoring");
  assert.equal(
    finished.standings.scores[0].categories.card_bonus, 0,
    "E037-not-triggered: owning cattle at end scoring yields 0 bonus points",
  );
  assert.equal(finished.standings.scores[0].categories.cards, 0);
  const sum = Object.values(finished.standings.scores[0].categories).reduce((a, b) => a + b, 0);
  assert.equal(finished.standings.scores[0].total, sum);
  await saveAndReplay(ctx);
  assert.deepEqual(ctx.errors, []);
});

test("E037: awards +3 end-game bonus points when cattle is reduced to 0 before scoring", {
  timeout: 300000,
}, async t => {
  const {ctx, view: startView} = await acquireCattlePlayE037(t);
  let view = await driveUntil(ctx.api, startView,
    v => !v.decision && !v.harvest && !v.public.finished && v.public.active_player === 0,
    chooseIdle, 200);
  assert.equal(owner(view).pet, "cattle");
  view = await ctx.api("/api/free", {
    action: {DiscardAnimal: {animal: "cattle", source: "Pet", quantity: 1}},
  });
  assert.equal(owner(view).pet, null);
  assert.equal(animalCount(owner(view), "cattle"), 0, "cattle legally discarded via free action");

  const finished = await finishToGameEnd(ctx.api, view);
  assert.equal(animalCount(owner(finished), "cattle"), 0, "still 0 cattle at end scoring");
  assert.equal(
    finished.standings.scores[0].categories.card_bonus, 3,
    "E037-normal: 0 cattle at end scoring yields +3 bonus points",
  );
  assert.equal(finished.standings.scores[0].categories.cards, 0);
  const sum = Object.values(finished.standings.scores[0].categories).reduce((a, b) => a + b, 0);
  assert.equal(finished.standings.scores[0].total, sum);
  await saveAndReplay(ctx);
  assert.deepEqual(ctx.errors, []);
});
