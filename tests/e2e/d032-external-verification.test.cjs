"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, playOccupation, setupOccupation, start,
} = require("./support/verify-batch12.cjs");

// D032 木のくまで (Wood Rake), external Web verification candidate.
// Spec: data/bga-card-specs/D032.json (minor improvement, cost 1 wood, no
// prerequisite, printed points 0, ban_status none, eligible 2/3/4p).
// Effect: if at least 7 goods stood in fields before the final harvest (round
// 14), award 2 bonus points at end-game scoring.
//
// Every case starts from a legal seeded Web deal using the real D032
// definition extracted from the normal `implemented` pool. Fields, crops, and
// round progression come strictly from ordinary legal Web actions (no direct
// state injection). Playing D032, sowing, completing the final harvest, and
// saving/reloading/replaying all go through the real browser UI.

const SETUP_BOTH_ID = "E2E_SETUP_D032_BOTH";
const SETUP_GRAIN_ID = "E2E_SETUP_D032_GRAIN";
const SETUP_BOTH = setupOccupation(SETUP_BOTH_ID, {
  wood: 5,
  food: 30,
  grain: 10,
  vegetable: 10,
});
const SETUP_GRAIN = setupOccupation(SETUP_GRAIN_ID, {
  wood: 5,
  food: 30,
  grain: 10,
});

// Pure resource/food spaces with detail "None". Excludes farmland, sowing,
// meeting_place, lessons, improvements, building, fencing, family growth, and
// animal markets so filler steps cannot disturb field counts, crops, animals,
// start-player locking, or card bonuses.
const SAFE_IDLE_SPACES = [
  "day_laborer", "fishing", "clay_pit", "reed_bank", "hollow", "copse",
  "grove", "forest", "western_quarry", "eastern_quarry", "grain_seeds",
];

const NO_WOOD_IDLE_SPACES = SAFE_IDLE_SPACES.filter(
  id => !["forest", "copse", "grove"].includes(id),
);

function safeIdle(view) {
  const space = SAFE_IDLE_SPACES.find(id => view.legal.includes(id));
  return space ? [space, "None"] : null;
}

function noWoodIdle(view) {
  const space = NO_WOOD_IDLE_SPACES.find(id => view.legal.includes(id));
  return space ? [space, "None"] : null;
}

function fieldIndices(player) {
  return player.farm.flatMap((cell, index) => cell.tile?.Field ? [index] : []);
}

function emptyFieldIndices(player) {
  return player.farm.flatMap((cell, index) =>
    cell.tile?.Field && !cell.tile.Field.crop ? [index] : []);
}

function fieldGoods(player) {
  const grid = player.farm.reduce((sum, cell) =>
    sum + (cell.tile?.Field?.crop ? cell.tile.Field.remaining : 0), 0);
  const cardFields = (player.card_fields || []).reduce((sum, cf) =>
    sum + (cf.sown ? cf.remaining : 0), 0);
  return grid + cardFields;
}

function countFieldCrop(player, crop) {
  return player.farm.reduce((sum, cell) =>
    sum + (cell.tile?.Field?.crop === crop ? 1 : 0), 0);
}

function totalCrop(player, crop) {
  const supply = crop === "grain" ? player.supply.grain : player.supply.vegetable;
  const grid = player.farm.reduce((sum, cell) =>
    sum + (cell.tile?.Field?.crop === crop ? cell.tile.Field.remaining : 0), 0);
  const cardFields = (player.card_fields || []).reduce((sum, cf) =>
    sum + (cf.sown === crop ? cf.remaining : 0), 0);
  return supply + grid + cardFields;
}

function atLeastScore(n, thresholds) {
  if (n === 0) return -1;
  return thresholds.filter(threshold => n >= threshold).length;
}

function committed(view) {
  return {
    round: view.public.round,
    board: view.public,
    hand: view.hand,
    decision: view.decision,
    harvest: view.harvest,
    last_actions: view.last_actions,
  };
}

async function saveText(ctx) {
  const saved = await ctx.api("/api/save", {});
  assert.equal(typeof saved.save_text, "string");
  return saved.save_text;
}

async function saveTextUi(ctx) {
  const waiting = ctx.page.waitForResponse(response =>
    new URL(response.url()).pathname === "/api/save" && response.request().method() === "POST");
  await ctx.page.locator("#saveGame").click();
  const response = await waiting;
  const body = await response.text();
  assert.equal(response.ok(), true, `/api/save rejected: ${body.slice(0, 400)}`);
  const saved = JSON.parse(body);
  assert.equal(typeof saved.save_text, "string");
  return saved.save_text;
}

async function loadUi(ctx, text) {
  const waiting = ctx.page.waitForResponse(response =>
    new URL(response.url()).pathname === "/api/load" && response.request().method() === "POST");
  await ctx.page.locator("#loadGame").setInputFiles({
    name: "d032-verification-save.json",
    mimeType: "application/json",
    buffer: Buffer.from(text),
  });
  const response = await waiting;
  const body = await response.text();
  assert.equal(response.ok(), true, `/api/load rejected: ${body.slice(0, 400)}`);
  await ctx.page.waitForFunction(() => typeof state !== "undefined" && !busy);
  return JSON.parse(body);
}

async function stateView(page) {
  const response = await page.request.get(new URL("/api/state", page.url()).href);
  const body = await response.text();
  assert.equal(response.ok(), true, `/api/state rejected: ${body.slice(0, 400)}`);
  return JSON.parse(body);
}

async function previewConfirmUi(ctx) {
  const previewWaiting = ctx.page.waitForResponse(response =>
    new URL(response.url()).pathname === "/api/preview" && response.request().method() === "POST");
  await ctx.page.locator("#actionPreview").click();
  const previewResponse = await previewWaiting;
  const previewBody = await previewResponse.text();
  assert.equal(previewResponse.ok(), true, `/api/preview rejected: ${previewBody.slice(0, 400)}`);
  assert.deepEqual(JSON.parse(previewBody), {legal: true}, "UI preview must accept the legal move");
  const played = await ctx.uiPost("/api/play", () => ctx.page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  await ctx.page.waitForFunction(() => !busy);
  await ctx.page.locator("#editor").waitFor({state: "hidden"}).catch(() => {});
  return played.view;
}

async function playD032Ui(ctx, view) {
  const space = view.legal.includes("meeting_place")
    ? "meeting_place"
    : "major_improvement";
  assert.ok(
    space === "meeting_place" || view.legal.includes("major_improvement"),
    "D032 requires a legal minor-improvement play space",
  );
  await ctx.reload();
  await ctx.openSpace(space);
  if (space === "major_improvement") {
    await ctx.page.locator("#buyKind").selectOption("minor");
  }
  await ctx.page.locator("#minor").selectOption("D032");
  const after = await previewConfirmUi(ctx);
  return {space, view: after};
}

async function sowInRoundUi(ctx, view, crops) {
  const space = view.legal.includes("grain_utilization")
    ? "grain_utilization"
    : "cultivation";
  assert.ok(
    space === "grain_utilization" || view.legal.includes("cultivation"),
    `expected a legal sowing space in round ${view.public.round}`,
  );
  const targets = emptyFieldIndices(view.public.players[0]).slice(0, crops.length);
  assert.equal(targets.length, crops.length, `need ${crops.length} empty plowed fields`);
  const plantText = targets
    .map((cell, index) => `${cell}:${crops[index] === "grain" ? "小麦" : "野菜"}`)
    .join(",");
  await ctx.reload();
  await ctx.openSpace(space);
  if (space === "cultivation") {
    await ctx.page.locator("#plow").fill("");
  }
  await ctx.page.locator("#plants").fill(plantText);
  return previewConfirmUi(ctx);
}

async function plowFieldsTo(ctx, view, targetCount) {
  let current = view;
  while (fieldIndices(current.public.players[0]).length < targetCount) {
    current = await driveUntil(ctx.api, current, v =>
      v.legal.includes("farmland") &&
      (v.detail_hints?.farmland?.plow_cells?.length ?? 0) > 0 &&
      !v.decision && !v.harvest,
    safeIdle, 600);
    const cell = current.detail_hints.farmland.plow_cells[0];
    current = await ctx.api("/api/play", {space: "farmland", detail: {Plow: {cell}}});
  }
  assert.equal(fieldIndices(current.public.players[0]).length, targetCount);
  return current;
}

async function driveToSowRound(ctx, view, sowRound) {
  const choose = v => {
    // Lock start player in the preceding round so the human chooses the sowing
    // space first at the start of `sowRound`.
    if (v.public.round === sowRound - 1 && v.legal.includes("meeting_place")) {
      return ["meeting_place", "None"];
    }
    if (v.public.round < sowRound - 1 && v.public.start_player !== 0 &&
        v.legal.includes("meeting_place")) {
      return ["meeting_place", "None"];
    }
    return safeIdle(v);
  };
  return driveUntil(ctx.api, view, v =>
    v.public.round === sowRound &&
    !v.decision && !v.harvest &&
    (v.legal.includes("grain_utilization") || v.legal.includes("cultivation")),
  choose, 800);
}

async function driveToHarvestBoundary(ctx, view, round) {
  let current = view;
  for (let step = 0; step < 200; step++) {
    assert.equal(current.decision, null, `unexpected decision ${current.decision?.type}`);
    if (current.harvest) {
      assert.equal(current.public.round, round, `unexpected harvest in round ${current.public.round}`);
      assert.equal(current.harvest.phase, "feeding", "harvest must pause at feeding boundary");
      return current;
    }
    assert.equal(current.public.finished, false, `game finished before round ${round} harvest`);
    const action = safeIdle(current);
    assert.ok(action, `no legal safe action at round ${current.public.round}`);
    current = await ctx.api("/api/play", {space: action[0], detail: action[1]});
  }
  throw new Error(`did not reach round ${round} harvest boundary`);
}

async function submitHarvestModalUi(ctx, expectedPhase) {
  const button = ctx.page.locator("#actions").getByRole("button", {
    name: "収穫の詳細を指定",
    exact: true,
  });
  await button.waitFor({state: "visible"});
  await button.click();
  await ctx.page.locator("#editor").waitFor({state: "visible"});
  const waiting = ctx.page.waitForResponse(response =>
    new URL(response.url()).pathname === "/api/harvest" && response.request().method() === "POST");
  await ctx.page.locator("#confirm").click();
  const response = await waiting;
  const body = await response.text();
  assert.equal(response.ok(), true, `/api/harvest (${expectedPhase}) rejected: ${body.slice(0, 400)}`);
  await ctx.page.waitForFunction(() => !busy);
  await ctx.page.locator("#editor").waitFor({state: "hidden"}).catch(() => {});
  return JSON.parse(body);
}

async function finishFinalHarvestUi(ctx, boundaryView) {
  await ctx.reload();
  await ctx.page.waitForFunction(() =>
    state?.public?.round === 14 && state?.harvest?.phase === "feeding" && !busy);
  const afterFeeding = await submitHarvestModalUi(ctx, "feeding");
  assert.equal(afterFeeding.harvest?.phase, "breeding", "round 14 feeding advances to breeding");
  assert.equal(afterFeeding.public.finished, false);
  await ctx.page.waitForFunction(() =>
    state?.public?.round === 14 && state?.harvest?.phase === "breeding" && !busy);
  const finished = await submitHarvestModalUi(ctx, "breeding");
  assert.equal(finished.public.finished, true, "round 14 breeding finishes the game");
  assert.equal(finished.harvest, null);
  assert.equal(finished.decision, null);
  assert.equal(finished.public.players[0].supply.food,
    boundaryView.harvest.preview.players[0].supply.food - finished.public.players[0].family * 2,
    "stored food pays round 14 feeding without spending crops");
  return finished;
}

function assertFinalScore(view, expectedBonus) {
  const owner = view.public.players[0];
  const score = view.standings.scores[0];
  const otherScore = view.standings.scores[1];
  const categorySum = Object.values(score.categories).reduce((sum, value) => sum + value, 0);
  assert.equal(score.total, categorySum, "standings total equals sum of category scores");
  assert.equal(score.categories.fields, 2, "3 fields score 2 points");
  assert.equal(score.categories.grain, atLeastScore(totalCrop(owner, "grain"), [1, 4, 6, 8]));
  const vegCount = totalCrop(owner, "vegetable");
  assert.equal(score.categories.vegetables, vegCount === 0 ? -1 : Math.min(4, vegCount));
  assert.equal(score.categories.cards, 0, "D032 printed points are 0");
  assert.equal(score.categories.card_bonus, expectedBonus, `expected D032 card_bonus ${expectedBonus}`);
  assert.equal(otherScore.categories.card_bonus, 0, "other seat receives no D032 bonus");
}

async function assertSaveReloadReplay(ctx, expectedView, expectedSnapshot, expectedBonus, expectedPost) {
  const text = await saveTextUi(ctx);
  const save = JSON.parse(text);
  assert.equal(save.game.public.players[0].field_goods_before_final_harvest, expectedSnapshot);
  const beforeReload = await stateView(ctx.page);
  assert.deepEqual(committed(beforeReload), committed(expectedView));
  await ctx.reload();
  const loaded = await loadUi(ctx, text);
  assert.deepEqual(committed(loaded), committed(expectedView), "replayed view matches finished view");
  assert.deepEqual(loaded.standings, expectedView.standings, "replayed standings match");
  assert.equal(loaded.public.players[0].field_goods_before_final_harvest, expectedSnapshot);
  assert.equal(fieldGoods(loaded.public.players[0]), expectedPost);
  assert.equal(loaded.standings.scores[0].categories.card_bonus, expectedBonus);
  assert.equal(await saveText(ctx), text, "save/reload/replay is byte-identical");
}

test("D032 external Web: normal implemented pool includes legal D032 for 2/3/4p", {
  timeout: 120000,
}, async t => {
  const ctx = await start(t, {players: 2, cardIds: ["D032"]});
  for (const players of [2, 3, 4]) {
    const view = await ctx.api("/api/new", {players, seed: 1, budget: 1, preset: "implemented"});
    const card = view.card_definitions.find(entry => entry.id === "D032");
    assert.ok(card, `D032 must be in implemented pool for ${players}p`);
    assert.equal(card.kind, "minor_improvement");
    assert.deepEqual(card.cost, [["wood", 1]]);
    assert.equal(card.points, 0);
    assert.equal(card.post_play, undefined, "default PlayedArea post_play is omitted");
    assert.deepEqual(card.effects, [
      {EndGameBonus: {rule: {fields_goods_before_final_harvest: 7}}},
    ]);
  }
  const starter = await ctx.api("/api/new", {players: 2, seed: 1, budget: 1, preset: "verified"});
  assert.equal(
    starter.card_definitions.some(entry => entry.id === "D032"),
    false,
    "D032 is outside the 2p base starter preset",
  );
  assert.deepEqual(ctx.errors, []);
});

test("D032 external Web: rejected without wood and leaves saved state unchanged", {
  timeout: 120000,
}, async t => {
  const ctx = await start(t, {players: 2, cardIds: ["D032"]});
  const view = await driveUntil(ctx.api, ctx.view, v =>
    !v.decision && !v.harvest &&
    (v.legal.includes("meeting_place") || v.legal.includes("major_improvement")),
  noWoodIdle, 100);
  const space = view.legal.includes("meeting_place") ? "meeting_place" : "major_improvement";
  assert.equal(view.public.players[0].supply.wood, 0, "human has no wood");
  assert.ok(view.hand.includes("D032"), "D032 is in hand");
  const beforeSave = await saveText(ctx);
  const rejected = await ctx.page.request.post(new URL("/api/play", ctx.page.url()).href, {
    data: {space, detail: {PlayMinor: {card_id: "D032"}}},
  });
  assert.equal(rejected.ok(), false, "D032 play without 1 wood must be rejected");
  assert.equal(await saveText(ctx), beforeSave, "rejected play leaves saved state unchanged");
  const after = await stateView(ctx.page);
  assert.equal(after.public.players[0].played_cards.includes("D032"), false);
  assert.equal(after.hand.includes("D032"), true);
  assert.deepEqual(ctx.errors, []);
});

const HARVEST_CASES = [
  {
    name: "round 13 nine goods fall to six before final harvest -> 0 bonus (supply excluded)",
    setupId: SETUP_GRAIN_ID,
    setup: SETUP_GRAIN,
    playCard: true,
    sowRound: 13,
    crops: ["grain", "grain", "grain"],
    expectedPreR14Snapshot: 6,
    expectedPostR14Goods: 3,
    expectedBonus: 0,
  },
  {
    name: "round 14 exact boundary seven goods fall to four after harvest -> +2 bonus",
    setupId: SETUP_BOTH_ID,
    setup: SETUP_BOTH,
    playCard: true,
    sowRound: 14,
    crops: ["grain", "vegetable", "vegetable"],
    expectedPreR14Snapshot: 7,
    expectedPostR14Goods: 4,
    expectedBonus: 2,
  },
  {
    name: "round 14 nine goods fall to six after harvest -> +2 bonus",
    setupId: SETUP_BOTH_ID,
    setup: SETUP_BOTH,
    playCard: true,
    sowRound: 14,
    crops: ["grain", "grain", "grain"],
    expectedPreR14Snapshot: 9,
    expectedPostR14Goods: 6,
    expectedBonus: 2,
  },
  {
    name: "round 14 seven goods without playing D032 -> snapshot 7 and 0 bonus",
    setupId: SETUP_BOTH_ID,
    setup: SETUP_BOTH,
    playCard: false,
    sowRound: 14,
    crops: ["grain", "vegetable", "vegetable"],
    expectedPreR14Snapshot: 7,
    expectedPostR14Goods: 4,
    expectedBonus: 0,
  },
];

for (const spec of HARVEST_CASES) {
  test(`D032 external Web: ${spec.name}`, {
    timeout: 240000,
  }, async t => {
    const ctx = await start(t, {
      players: 2,
      cardIds: ["D032", spec.setupId],
      definitions: {[spec.setupId]: spec.setup},
    });
    let view = await driveUntil(ctx.api, ctx.view, v =>
      v.legal.includes("lessons") && !v.decision && !v.harvest,
    safeIdle, 100);
    view = await playOccupation(ctx, spec.setupId, "lessons");

    if (spec.playCard) {
      view = await driveUntil(ctx.api, view, v =>
        !v.decision && !v.harvest &&
        (v.legal.includes("meeting_place") || v.legal.includes("major_improvement")),
      safeIdle, 200);
      const woodBefore = view.public.players[0].supply.wood;
      const played = await playD032Ui(ctx, view);
      view = played.view;
      assert.equal(view.public.players[0].supply.wood, woodBefore - 1, "D032 costs 1 wood");
      assert.equal(view.public.players[0].played_cards.includes("D032"), true);
      assert.equal(view.hand.includes("D032"), false);
      assert.equal(view.public.players[0].card_points, 0);
      assert.equal(view.decision, null);
      assert.equal(view.standings.scores[0].categories.card_bonus, 0);

      // Duplicate play from hand must be rejected without mutating state.
      const saveBeforeDup = await saveText(ctx);
      const dup = await ctx.page.request.post(new URL("/api/play", ctx.page.url()).href, {
        data: {space: played.space, detail: {PlayMinor: {card_id: "D032"}}},
      });
      assert.equal(dup.ok(), false, "played D032 cannot be played again");
      assert.equal(await saveText(ctx), saveBeforeDup);
    }

    view = await plowFieldsTo(ctx, view, 3);
    assert.ok(view.public.round < spec.sowRound, "all 3 fields plowed before sow round");
    view = await driveToSowRound(ctx, view, spec.sowRound);
    view = await sowInRoundUi(ctx, view, spec.crops);
    const expectedSownGoods = spec.crops.reduce((sum, crop) => sum + (crop === "grain" ? 3 : 2), 0);
    assert.equal(fieldGoods(view.public.players[0]), expectedSownGoods, "sown fields hold expected goods");

    if (spec.sowRound === 13) {
      const r13Boundary = await driveToHarvestBoundary(ctx, view, 13);
      assert.equal(fieldGoods(r13Boundary.public.players[0]), 9);
      assert.equal(r13Boundary.public.players[0].field_goods_before_final_harvest, undefined);
      assert.equal(r13Boundary.harvest.preview.players[0].field_goods_before_final_harvest, undefined,
        "round 13 harvest must not capture the final-harvest snapshot");
      assert.equal(r13Boundary.standings.scores[0].categories.card_bonus, 0);
      view = await finishHarvest(ctx.api, r13Boundary);
      assert.equal(view.public.round, 14);
      assert.equal(fieldGoods(view.public.players[0]), 6, "round 13 harvest reduces 9 field goods to 6");
      assert.equal(view.public.players[0].field_goods_before_final_harvest, undefined);
      assert.equal(view.standings.scores[0].categories.card_bonus, 0);
    }

    // Verify pre-final-harvest save/reload/replay preserves crops and leaves snapshot absent.
    const preSaveText = await saveText(ctx);
    const preView = await stateView(ctx.page);
    await ctx.reload();
    const preLoaded = await loadUi(ctx, preSaveText);
    assert.deepEqual(committed(preLoaded), committed(preView));
    assert.equal(preLoaded.public.players[0].field_goods_before_final_harvest, undefined);
    assert.equal(fieldGoods(preLoaded.public.players[0]), spec.expectedPreR14Snapshot);
    assert.equal(await saveText(ctx), preSaveText);
    view = preLoaded;

    const r14Boundary = await driveToHarvestBoundary(ctx, view, 14);
    const grainFields = countFieldCrop(r14Boundary.public.players[0], "grain");
    const vegFields = countFieldCrop(r14Boundary.public.players[0], "vegetable");
    assert.equal(fieldGoods(r14Boundary.public.players[0]), spec.expectedPreR14Snapshot);
    assert.equal(r14Boundary.public.players[0].field_goods_before_final_harvest, undefined,
      "snapshot is not committed before finishing the final harvest");
    assert.equal(
      r14Boundary.harvest.preview.players[0].field_goods_before_final_harvest,
      spec.expectedPreR14Snapshot,
      "round 14 harvest preview captures pre-decrement field goods",
    );
    assert.equal(
      fieldGoods(r14Boundary.harvest.preview.players[0]),
      spec.expectedPostR14Goods,
      "harvest preview decrements each planted field by 1 good",
    );
    assert.equal(r14Boundary.standings.scores[0].categories.card_bonus, 0);

    const finished = await finishFinalHarvestUi(ctx, r14Boundary);
    assert.equal(
      finished.public.players[0].field_goods_before_final_harvest,
      spec.expectedPreR14Snapshot,
    );
    assert.equal(fieldGoods(finished.public.players[0]), spec.expectedPostR14Goods);
    assert.equal(
      finished.public.players[0].supply.grain,
      r14Boundary.public.players[0].supply.grain + grainFields,
      "each grain field yields 1 grain into supply",
    );
    assert.equal(
      finished.public.players[0].supply.vegetable,
      r14Boundary.public.players[0].supply.vegetable + vegFields,
      "each vegetable field yields 1 vegetable into supply",
    );
    assertFinalScore(finished, spec.expectedBonus);
    const ownerTabText = await ctx.page.locator("#tabs button").first().textContent();
    assert.ok(
      ownerTabText.includes(`${finished.standings.scores[0].total}点`),
      `owner tab displays final total score (${ownerTabText})`,
    );

    await assertSaveReloadReplay(
      ctx,
      finished,
      spec.expectedPreR14Snapshot,
      spec.expectedBonus,
      spec.expectedPostR14Goods,
    );
    assert.deepEqual(ctx.errors, []);
  });
}
