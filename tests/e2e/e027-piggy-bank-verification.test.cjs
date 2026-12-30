"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  finishHarvest,
  loadSaveText,
  playMinor,
  playOccupation,
  readSave,
  saveReload,
  setupOccupation,
  start,
} = require("./support/verify-batch7.cjs");

const owner = v => v.public.players[0];
const quietSpaces = [
  "day_laborer", "fishing", "forest", "clay_pit",
  "reed_bank", "hollow", "copse", "grove", "grain_seeds",
];
const quiet = v => {
  const space = quietSpaces.find(id => v.legal.includes(id));
  return space ? [space, "None"] : null;
};

async function driveToHarvestOrRound(api, view, targetRound) {
  let current = view;
  for (let i = 0; i < 200; i++) {
    if (current.decision) return current;
    if (current.harvest) return current;
    if (current.public.finished || current.public.round >= targetRound) return current;
    const action = quiet(current);
    assert.ok(action, `no filler space at round ${current.public.round}`);
    current = await api("/api/play", {space: action[0], detail: action[1]});
  }
  throw new Error("driveToHarvestOrRound exceeded step budget");
}

async function assertReplayMatches(ctx, view) {
  const before = await readSave(ctx);
  assert.ok(before.game.log.integrity_hash, "canonical save must carry integrity_hash");
  const loaded = await saveReload(ctx, restored => {
    assert.deepEqual(restored.public, view.public);
    assert.deepEqual(restored.decision, view.decision);
  });
  const after = await readSave(ctx);
  assert.equal(after.game.log.integrity_hash, before.game.log.integrity_hash);
  return loaded;
}

async function driveToSpace(api, view, space) {
  let current = view;
  for (let i = 0; i < 40; i++) {
    assert.equal(current.decision, null, `unexpected decision ${current.decision?.type}`);
    if (current.harvest) {
      current = await finishHarvest(api, current);
      continue;
    }
    if (current.legal.includes(space)) return current;
    const a = quiet(current);
    assert.ok(a, `no filler space at round ${current.public.round}`);
    current = await api("/api/play", {space: a[0], detail: a[1]});
  }
  throw new Error(`could not reach legal space ${space}`);
}

test("E027: R4 post-harvest offer supports pending reload, accept, decline, and canonical replay", {
  timeout: 120000,
}, async t => {
  const setup = "E2E_SETUP_E027_V";
  const ctx = await start(t, {
    players: 2,
    cardIds: ["E027", setup],
    definitions: {[setup]: setupOccupation(setup, {food: 16})},
  });
  let view = await driveToSpace(ctx.api, ctx.view, "lessons");
  view = await playOccupation(ctx, setup, "lessons");
  view = await driveToSpace(ctx.api, view, "meeting_place");
  view = await playMinor(ctx, "E027", "meeting_place");
  assert.ok(owner(view).played_cards.includes("E027"));

  view = await driveToHarvestOrRound(ctx.api, view, 14);
  assert.ok(view.harvest, "expected round-4 harvest");
  view = await finishHarvest(ctx.api, view);
  assert.equal(view.decision?.type, "e027_after_harvest_food_deposit");

  const pendingSave = (await ctx.api("/api/save", {})).save_text;
  view = await assertReplayMatches(ctx, view);
  const foodBefore = owner(view).supply.food;
  const storedBefore = view.public.card_accumulations?.["0"]?.E027?.food ?? 0;
  assert.equal(storedBefore, 0);

  // Accept path
  await ctx.reload();
  const accepted = await ctx.uiPost("/api/decision", () => ctx.page.locator("#e027Deposit").click());
  assert.equal(accepted.ok, true, accepted.text);
  assert.equal(accepted.view.decision, null);
  assert.equal(owner(accepted.view).supply.food, foodBefore - 1);
  assert.equal(accepted.view.public.card_accumulations?.["0"]?.E027?.food ?? 0, 1);
  await assertReplayMatches(ctx, accepted.view);

  // Decline path from identical pending save
  const pendingAgain = await loadSaveText(ctx, pendingSave);
  assert.equal(pendingAgain.decision?.type, "e027_after_harvest_food_deposit");
  const declined = await ctx.uiPost("/api/decision", () => ctx.page.locator("#e027Decline").click());
  assert.equal(declined.ok, true, declined.text);
  assert.equal(declined.view.decision, null);
  assert.equal(owner(declined.view).supply.food, foodBefore);
  assert.equal(declined.view.public.card_accumulations?.["0"]?.E027?.food ?? 0, 0);
  await assertReplayMatches(ctx, declined.view);
  assert.deepEqual(ctx.errors, []);
});

test("E027: end-of-work-phase deposits on all rounds and anytime 6-food free major build", {
  timeout: 120000,
  todo: "P0/P1: E027はPostHarvestPurchase(収穫終了後=R4/7/9/11/13/14の計6回)のみ提示され非収穫ラウンドの労働フェイズ終わりに提示されない。そのため6食料到達がR14収穫後となりMajorImprovementFreeFromCardは通常14R対局で到達不能。さらにSpendCardCounterForMajorImprovement(anytime無料大進歩建設)のカード定義・Web free_action_hints・UIも未配線",
}, async t => {
  const setup = "E2E_SETUP_E027_G";
  const ctx = await start(t, {
    players: 2,
    cardIds: ["E027", setup],
    definitions: {[setup]: setupOccupation(setup, {food: 24})},
  });
  let view = await driveToSpace(ctx.api, ctx.view, "lessons");
  view = await playOccupation(ctx, setup, "lessons");
  view = await driveToSpace(ctx.api, view, "meeting_place");
  const playRound = view.public.round;
  view = await playMinor(ctx, "E027", "meeting_place");
  const nextRound = await driveToHarvestOrRound(ctx.api, view, playRound + 1);
  assert.equal(
    nextRound.decision?.type,
    "e027_after_harvest_food_deposit",
    `E027 must offer a food deposit at the end of round ${playRound} (non-harvest work phase)`,
  );
  assert.ok(
    nextRound.free_action_hints?.spend_card_counter_major_improvement,
    "E027 must expose anytime 6-food free major improvement build when funded",
  );
});
