"use strict";

// E039 絵筆 (Paintbrush) external Web verification.
// Spec: data/bga-card-specs/E039.json (minor improvement, cost 1 wood,
// prerequisite 1 boar, printed points 0; once per harvest feeding phase,
// convert exactly 1 clay into 2 food or 1 bonus point, optional).
// Uses the real E039 definition from preset "implemented" dealt through
// /api/new plus a resource-only setup occupation played through the normal
// Web UI. Boar is acquired genuinely via pig_market (never injected).

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, playMinor, playOccupation, setupOccupation, start,
} = require("./support/verify-batch12.cjs");
const {loadSaveText} = require("./support/verify-batch2.cjs");

const CARD = "E039";
const SETUP = "E2E_SETUP_E039";
const FEED_PRIORITIES = [
  "stored_food", "joinery", "pottery", "basketry", "vegetables",
  "grain", "sheep", "boar", "cattle",
];
const HARVEST_ROUNDS = new Set([4, 7, 9, 11, 13, 14]);
const NO_CROP_IDLE = [
  "day_laborer", "fishing", "forest", "clay_pit", "reed_bank",
  "western_quarry", "eastern_quarry", "copse", "grove", "hollow",
  "traveling_players", "resource_market",
];
const NO_FOOD_NO_CLAY_IDLE = [
  "forest", "copse", "grove", "western_quarry", "eastern_quarry",
  "reed_bank", "meeting_place",
];
const WOOD_SPACES = ["forest", "copse", "grove"];

const owner = view => (view.public ?? view).players[0];
const bonusOf = player => player.bonus_points ?? 0;

function chooseNoCrop(view) {
  const space = NO_CROP_IDLE.find(id => view.legal.includes(id));
  if (space) return [space, "None"];
  if (view.legal.includes("meeting_place")) return ["meeting_place", "None"];
  return null;
}

function chooseNoFoodNoClay(view) {
  const space = NO_FOOD_NO_CLAY_IDLE.find(id => view.legal.includes(id));
  if (space) return [space, "None"];
  return chooseNoCrop(view);
}

function chooseHoldingStartPlayer(fromRound) {
  return view => {
    if (view.public.round >= fromRound && view.public.start_player !== 0 &&
        view.legal.includes("meeting_place")) {
      return ["meeting_place", "None"];
    }
    return chooseNoCrop(view);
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
  return {loaded, save: before};
}

async function rawPost(ctx, route, data) {
  const response = await ctx.page.request.post(new URL(route, ctx.page.url()).href, {
    headers: {"content-type": "application/json"},
    data,
  });
  const text = await response.text();
  return {ok: response.ok(), status: response.status(), text};
}

async function rejectAndKeepSave(ctx, route, data, label) {
  const before = await saveText(ctx);
  const res = await rawPost(ctx, route, data);
  assert.equal(res.ok, false, `${label} must be rejected: ${res.text}`);
  assert.equal(await saveText(ctx), before, `${label} must leave save unchanged`);
}

async function advanceToFeeding(api, view, choose = chooseNoCrop, maxSteps = 200) {
  let current = view;
  for (let step = 0; step < maxSteps; step++) {
    if (current.harvest) {
      assert.equal(current.harvest.phase, "feeding", "stop at feeding before submitting plan");
      return current;
    }
    assert.equal(current.decision, null, `unexpected decision ${current.decision?.type}`);
    const action = choose(current);
    assert.ok(action, `no legal action at round ${current.public.round}`);
    current = await api("/api/play", {space: action[0], detail: action[1]});
  }
  throw new Error("did not reach harvest feeding phase within step budget");
}

async function adjustSupply(api, view, {foodTarget = null, clayTarget = null}) {
  let current = view;
  if (foodTarget !== null) {
    const food = owner(current).supply.food;
    assert.ok(food >= foodTarget, `expected food ${food} >= ${foodTarget}`);
    if (food > foodTarget) {
      current = await api("/api/free", {
        action: {DiscardGood: {good: "food", quantity: food - foodTarget}},
      });
    }
    assert.equal(owner(current).supply.food, foodTarget);
  }
  if (clayTarget !== null) {
    const clay = owner(current).supply.clay;
    assert.ok(clay >= clayTarget, `expected clay ${clay} >= ${clayTarget}`);
    if (clay > clayTarget) {
      current = await api("/api/free", {
        action: {DiscardGood: {good: "clay", quantity: clay - clayTarget}},
      });
    }
    assert.equal(owner(current).supply.clay, clayTarget);
  }
  return current;
}

async function openFeedingForm(ctx) {
  await ctx.reload();
  await ctx.page.getByRole("button", {name: "収穫の詳細を指定", exact: true}).click();
}

async function setupWithBoarAndE039(t, {wood = 1, clay = 3, food = 24, checkNonOwnerAtR4 = false, checkZeroWood = false} = {}) {
  const setup = setupOccupation(SETUP, {food, wood, clay});
  const ctx = await start(t, {
    players: 2,
    cardIds: [CARD, SETUP],
    definitions: {[SETUP]: setup},
  });
  const {api, page} = ctx;

  let view = await playOccupation(ctx, SETUP);
  assert.ok(owner(view).played_cards.includes(SETUP));
  assert.equal(owner(view).pet, null);

  if (checkNonOwnerAtR4) {
    // Non-owner at R4 harvest (with clay >= 1): UI hides E039 and direct API is a no-op.
    view = await advanceToFeeding(api, view, chooseNoCrop);
    assert.equal(view.public.round, 4);
    const beforeR4 = owner(view.harvest.preview);
    assert.ok(beforeR4.supply.clay >= 1);
    assert.equal(beforeR4.played_cards.includes(CARD), false);
    await openFeedingForm(ctx);
    assert.equal(await page.locator("#e039Paintbrush").count(), 0, "non-owner must not see E039 option");
    view = await api("/api/harvest", {
      feeding: {
        priorities: FEED_PRIORITIES,
        preserve_pairs_first: true,
        extra_crafting: [],
        e039_paintbrush: "clay1_for_bonus1",
      },
    });
    assert.equal(view.harvest?.phase, "breeding");
    const previewR4 = owner(view.harvest.preview);
    assert.equal(previewR4.supply.clay, beforeR4.supply.clay, "non-owner spends no clay");
    assert.equal(bonusOf(previewR4), bonusOf(beforeR4), "non-owner gains no bonus point");
    view = await finishHarvest(api, view);
  }

  // Reject playing E039 with 0 boar (prerequisite: 1 boar).
  if (wood >= 1) {
    view = await driveUntil(api, view,
      v => !v.decision && !v.harvest && v.legal.includes("meeting_place"),
      chooseNoCrop, 200);
    await rejectAndKeepSave(
      ctx, "/api/play",
      {space: "meeting_place", detail: {PlayMinor: {card_id: CARD}}},
      "E039 without boar",
    );
  }

  // Hold start player from round 7 so player 0 gets pig_market (Stage 3: R8-9).
  view = await driveUntil(api, view,
    v => !v.decision && !v.harvest &&
      v.legal.includes("pig_market") &&
      (v.public.animal_accumulations?.pig_market ?? 0) > 0,
    chooseHoldingStartPlayer(7), 400);

  const accumulated = view.public.animal_accumulations.pig_market;
  assert.ok(accumulated >= 1, "pig_market must hold at least 1 boar");
  await ctx.reload();
  await ctx.openSpace("pig_market");
  await page.locator("#pet").check();
  if (accumulated > 1) {
    await page.locator("#discard").fill(String(accumulated - 1));
  }
  const tookBoar = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(tookBoar.ok, true, tookBoar.text);
  view = tookBoar.view;
  assert.equal(owner(view).pet, "boar", "acquired 1 boar as house pet via Web UI");

  if (checkZeroWood) {
    view = await driveUntil(api, view,
      v => !v.decision && !v.harvest && v.legal.includes("meeting_place"),
      chooseNoCrop, 200);
    // Reaching the pig market legitimately may have yielded wood on a
    // quiet action. Discard it through the actual free-action endpoint.
    const woodBeforeReject = owner(view).supply.wood;
    if (woodBeforeReject > 0) {
      view = await api("/api/free", {
        action: {DiscardGood: {good: "wood", quantity: woodBeforeReject}},
      });
    }
    assert.equal(owner(view).supply.wood, 0);
    await rejectAndKeepSave(
      ctx, "/api/play",
      {space: "meeting_place", detail: {PlayMinor: {card_id: CARD}}},
      "E039 without wood",
    );
    view = await driveUntil(api, view,
      v => !v.decision && !v.harvest && WOOD_SPACES.some(s => v.legal.includes(s)),
      chooseNoCrop, 200);
    const woodSpace = WOOD_SPACES.find(s => view.legal.includes(s));
    view = await api("/api/play", {space: woodSpace, detail: "None"});
    assert.ok(owner(view).supply.wood >= 1, "gained wood legitimately");
  }

  // Play E039 through the real Web UI.
  view = await driveUntil(api, view,
    v => !v.decision && !v.harvest &&
      (v.legal.includes("meeting_place") || v.legal.includes("major_improvement")),
    chooseNoCrop, 400);
  const playSpace = view.legal.includes("meeting_place") ? "meeting_place" : "major_improvement";
  const woodBefore = owner(view).supply.wood;
  const pointsBefore = view.standings.scores[0].categories.cards;
  view = await playMinor(ctx, CARD, playSpace);
  assert.ok(owner(view).played_cards.includes(CARD), "E039 moved to played_cards");
  assert.equal(view.hand.includes(CARD), false, "E039 removed from hand");
  assert.equal(owner(view).supply.wood, woodBefore - 1, "E039 pays 1 wood");
  assert.equal(view.standings.scores[0].categories.cards, pointsBefore, "E039 printed points remain 0");

  // Reject duplicate play.
  view = await driveUntil(api, view,
    v => !v.decision && !v.harvest && v.legal.includes("meeting_place"),
    chooseNoCrop, 200);
  await rejectAndKeepSave(
    ctx, "/api/play",
    {space: "meeting_place", detail: {PlayMinor: {card_id: CARD}}},
    "duplicate E039 play",
  );
  return {ctx, view};
}

async function enterHarvestRoundAndAdjust(api, view, adjustments) {
  let current = await driveUntil(api, view,
    v => !v.decision && !v.harvest && v.public.active_player === 0 &&
      HARVEST_ROUNDS.has(v.public.round),
    chooseNoCrop, 200);
  current = await adjustSupply(api, current, adjustments);
  current = await advanceToFeeding(api, current, chooseNoFoodNoClay, 40);
  return current;
}

test("E039: appears in normal implemented pools for 2, 3, and 4 players", {
  timeout: 120000,
}, async t => {
  const ctx = await start(t, {players: 2, cardIds: [CARD]});
  for (const players of [2, 3, 4]) {
    const view = await ctx.api("/api/new", {players, seed: 1, budget: 1, preset: "implemented"});
    const card = view.card_definitions.find(item => item.id === CARD);
    assert.ok(card, `E039 must be present in the ${players}-player implemented pool`);
    assert.equal(card.kind, "minor_improvement");
    assert.deepEqual(card.cost, [["wood", 1]]);
    assert.equal(card.points, 0);
    assert.deepEqual(card.effects, [
      {Prerequisite: {rule: {minimum_animals: {animal: "boar", number: 1}}}},
      {HarvestFeedingOptionalExchange: {options: [
        {give: [["clay", 1]], take_field_grain: false, receive_food: 2, receive_points: 0, receive_animal: false},
        {give: [["clay", 1]], take_field_grain: false, receive_food: 0, receive_points: 1, receive_animal: false},
      ]}},
    ]);
  }
  assert.deepEqual(ctx.errors, []);
});

test("E039: rejects 0 wood, plays via Web UI, and default skip omits field from payload and save", {
  timeout: 300000,
}, async t => {
  const {ctx, view: ready} = await setupWithBoarAndE039(t, {wood: 0, clay: 3, food: 24, checkZeroWood: true});
  const feedingView = await advanceToFeeding(ctx.api, ready, chooseNoFoodNoClay, 200);
  const before = owner(feedingView.harvest.preview);
  assert.ok(before.supply.clay >= 1);
  assert.ok(before.supply.food >= 4);

  await openFeedingForm(ctx);
  const control = ctx.page.locator("#e039Paintbrush");
  assert.equal(await control.count(), 1, "owner with clay must see E039 selector");
  assert.deepEqual(
    await control.locator("option").evaluateAll(options => options.map(o => o.value)),
    ["skip", "clay1_for_food2", "clay1_for_bonus1"],
  );
  assert.equal(await control.inputValue(), "skip");

  const [sent, answer] = await Promise.all([
    ctx.page.waitForRequest(r => new URL(r.url()).pathname === "/api/harvest" && r.method() === "POST"),
    ctx.uiPost("/api/harvest", () => ctx.page.locator("#confirm").click()),
  ]);
  assert.equal(answer.ok, true, answer.text);
  assert.equal("e039_paintbrush" in sent.postDataJSON().feeding, false, "skip omits e039_paintbrush");
  const preview = owner(answer.view.harvest.preview);
  assert.equal(preview.supply.clay, before.supply.clay);
  assert.equal(preview.supply.food, before.supply.food - 4);
  assert.equal(bonusOf(preview), bonusOf(before));

  const committed = await finishHarvest(ctx.api, answer.view);
  assert.equal(owner(committed).supply.clay, before.supply.clay);
  assert.equal(bonusOf(owner(committed)), bonusOf(before));
  const {save} = await saveAndReplay(ctx);
  assert.equal(save.includes("e039_paintbrush"), false, "declined choice omitted from save JSON");
  assert.deepEqual(ctx.errors, []);
});

test("E039-food: non-owner R4 no-op, clay->2 food prevents begging, preview matches, reopens next harvest", {
  timeout: 300000,
}, async t => {
  const {ctx, view: ready} = await setupWithBoarAndE039(
    t, {wood: 1, clay: 3, food: 24, checkNonOwnerAtR4: true},
  );
  const feedingView = await enterHarvestRoundAndAdjust(ctx.api, ready, {foodTarget: 2});
  const firstHarvestRound = feedingView.public.round;
  const before = owner(feedingView.harvest.preview);
  assert.equal(before.family, 2);
  assert.equal(before.supply.food, 2);
  assert.equal(before.supply.grain, 0);
  assert.equal(before.supply.vegetable, 0);
  assert.ok(before.supply.clay >= 2, "keep at least 2 clay across two harvests");
  assert.equal(before.begging, 0);

  await openFeedingForm(ctx);
  await ctx.page.locator("#e039Paintbrush").selectOption("clay1_for_food2");
  const [sent, answer] = await Promise.all([
    ctx.page.waitForRequest(r => new URL(r.url()).pathname === "/api/harvest" && r.method() === "POST"),
    ctx.uiPost("/api/harvest", () => ctx.page.locator("#confirm").click()),
  ]);
  assert.equal(answer.ok, true, answer.text);
  assert.equal(sent.postDataJSON().feeding.e039_paintbrush, "clay1_for_food2");

  // Breeding preview must already reflect E039 (project_prepared_harvest_feeding fix).
  const preview = owner(answer.view.harvest.preview);
  assert.equal(preview.supply.clay, before.supply.clay - 1, "breeding preview shows -1 clay");
  assert.equal(preview.supply.food, 0, "breeding preview shows 2+2-4=0 food");
  assert.equal(preview.begging, 0, "E039 food branch covers the 2-food shortfall without begging");
  assert.equal(bonusOf(preview), bonusOf(before));

  const committed = await finishHarvest(ctx.api, answer.view);
  assert.equal(owner(committed).supply.clay, before.supply.clay - 1);
  assert.equal(owner(committed).supply.food, 0);
  assert.equal(owner(committed).begging, 0);
  const {save} = await saveAndReplay(ctx);
  assert.equal(save.includes("clay1_for_food2"), true);

  // Next harvest reopens E039 once-per-harvest option.
  const nextFeeding = await advanceToFeeding(ctx.api, committed, chooseNoFoodNoClay, 200);
  assert.ok(nextFeeding.public.round > firstHarvestRound, "next harvest is a later round");
  const before2 = owner(nextFeeding.harvest.preview);
  assert.equal(before2.supply.grain, 0);
  assert.equal(before2.supply.vegetable, 0);
  assert.ok(before2.supply.clay >= 1);
  await openFeedingForm(ctx);
  assert.equal(await ctx.page.locator("#e039Paintbrush").count(), 1, "E039 reopens next harvest");
  await ctx.page.locator("#e039Paintbrush").selectOption("clay1_for_food2");
  const nextAnswer = await ctx.uiPost("/api/harvest", () => ctx.page.locator("#confirm").click());
  assert.equal(nextAnswer.ok, true, nextAnswer.text);
  const owed2 = before2.family * 2;
  const expectedFood2 = Math.max(0, before2.supply.food + 2 - owed2);
  const expectedBegging2 = before2.begging + Math.max(0, owed2 - (before2.supply.food + 2));
  const preview2 = owner(nextAnswer.view.harvest.preview);
  assert.equal(preview2.supply.clay, before2.supply.clay - 1);
  assert.equal(preview2.supply.food, expectedFood2);
  assert.equal(preview2.begging, expectedBegging2);
  const committed2 = await finishHarvest(ctx.api, nextAnswer.view);
  assert.equal(owner(committed2).supply.clay, before2.supply.clay - 1);
  assert.equal(owner(committed2).supply.food, expectedFood2);
  assert.equal(owner(committed2).begging, expectedBegging2);
  await saveAndReplay(ctx);
  assert.deepEqual(ctx.errors, []);
});

test("E039-point: clay->1 bonus point updates preview and standings, invalid choice rejected", {
  timeout: 300000,
}, async t => {
  const {ctx, view: ready} = await setupWithBoarAndE039(t, {wood: 1, clay: 3, food: 24});
  const feedingView = await advanceToFeeding(ctx.api, ready, chooseNoFoodNoClay, 200);
  const before = owner(feedingView.harvest.preview);
  assert.ok(before.supply.clay >= 1);
  assert.ok(before.supply.food >= 4);
  const beforeBonus = bonusOf(before);
  const beforeCatBonus = feedingView.standings.scores[0].categories.bonus_points;

  // A waiting feeding/breeding window cannot be saved. Read the real
  // public and staged view before and after rejection instead.
  const readState = async () => {
    const response = await ctx.page.request.get(new URL("/api/state", ctx.page.url()).href);
    assert.ok(response.ok(), await response.text());
    return response.json();
  };
  const beforeInvalid = await readState();
  const rejected = await rawPost(ctx, "/api/harvest", {
    feeding: {
      priorities: FEED_PRIORITIES,
      preserve_pairs_first: true,
      extra_crafting: [],
      e039_paintbrush: "clay1_for_invalid",
    },
  });
  assert.equal(rejected.ok, false, rejected.text);
  assert.match(rejected.text, /clay1_for_invalid|unknown variant|invalid/i);
  const afterInvalid = await readState();
  assert.equal(afterInvalid.harvest?.phase, "feeding");
  assert.deepEqual(afterInvalid.public, beforeInvalid.public);
  assert.deepEqual(afterInvalid.harvest, beforeInvalid.harvest);

  await openFeedingForm(ctx);
  await ctx.page.locator("#e039Paintbrush").selectOption("clay1_for_bonus1");
  const [sent, answer] = await Promise.all([
    ctx.page.waitForRequest(r => new URL(r.url()).pathname === "/api/harvest" && r.method() === "POST"),
    ctx.uiPost("/api/harvest", () => ctx.page.locator("#confirm").click()),
  ]);
  assert.equal(answer.ok, true, answer.text);
  assert.equal(sent.postDataJSON().feeding.e039_paintbrush, "clay1_for_bonus1");

  const preview = owner(answer.view.harvest.preview);
  assert.equal(preview.supply.clay, before.supply.clay - 1, "breeding preview shows -1 clay");
  assert.equal(preview.supply.food, before.supply.food - 4, "point branch grants 0 food");
  assert.equal(bonusOf(preview), beforeBonus + 1, "breeding preview shows +1 bonus point");

  const committed = await finishHarvest(ctx.api, answer.view);
  assert.equal(owner(committed).supply.clay, before.supply.clay - 1);
  assert.equal(bonusOf(owner(committed)), beforeBonus + 1);
  assert.equal(committed.standings.scores[0].categories.bonus_points, beforeCatBonus + 1);
  const {save} = await saveAndReplay(ctx);
  assert.equal(save.includes("clay1_for_bonus1"), true);
  assert.deepEqual(ctx.errors, []);
});

test("E039-no-clay: hides UI selector and direct request resolves as no-op without partial payment", {
  timeout: 300000,
}, async t => {
  const {ctx, view: ready} = await setupWithBoarAndE039(t, {wood: 1, clay: 1, food: 24});
  const feedingView = await enterHarvestRoundAndAdjust(ctx.api, ready, {clayTarget: 0});
  const before = owner(feedingView.harvest.preview);
  assert.equal(before.supply.clay, 0);
  assert.ok(before.supply.food >= 4);

  await openFeedingForm(ctx);
  assert.equal(await ctx.page.locator("#e039Paintbrush").count(), 0, "0 clay hides E039 selector");

  const answer = await ctx.api("/api/harvest", {
    feeding: {
      priorities: FEED_PRIORITIES,
      preserve_pairs_first: true,
      extra_crafting: [],
      e039_paintbrush: "clay1_for_food2",
    },
  });
  assert.equal(answer.harvest?.phase, "breeding");
  const preview = owner(answer.harvest.preview);
  assert.equal(preview.supply.clay, 0);
  assert.equal(preview.supply.food, before.supply.food - 4, "no clay yields 0 food");
  assert.equal(bonusOf(preview), bonusOf(before), "no clay yields 0 bonus points");
  const committed = await finishHarvest(ctx.api, answer);
  assert.equal(owner(committed).supply.clay, 0);
  assert.equal(owner(committed).supply.food, before.supply.food - 4);
  await saveAndReplay(ctx);
  assert.deepEqual(ctx.errors, []);
});
