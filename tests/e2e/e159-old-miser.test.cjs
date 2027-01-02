"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, idle, loadSaveText, playOccupation, start,
} = require("./support/verify-batch7.cjs");

// E2E_SETUP_E159: 無コストの受動職業。E159 自体も無料なので、席0が
// プレイした直後に食料・木・葦を得る。得点や判定効果は持たない。
const SETUP = "E2E_SETUP_E159";
const SETUP_DEF = {
  id: SETUP,
  kind: "occupation",
  cost: [],
  points: 0,
  effects: [
    {OnPlayGain: {good: "food", amount: 12}},
    {OnPlayGain: {good: "wood", amount: 12}},
    {OnPlayGain: {good: "reed", amount: 12}},
  ],
};

const owner = view => view.public.players[0];

// `lessons` 職業スペースは席0のラウンド開始手番（workers_placed[0] === 0）
// でしか提供されない。その手番まで全席を待機させ、cardId をプレイする。
async function playOpeningOccupation(ctx, view, cardId) {
  let cur = await driveUntil(ctx.api, view,
    v => v.legal.includes("lessons") &&
      v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 &&
      !v.decision && !v.harvest &&
      v.hand.includes(cardId),
    idle, 800);
  assert.ok(cur.hand.includes(cardId), `${cardId} is in seat 0's hand at a lessons turn`);
  assert.ok(cur.legal.includes("lessons"), "lessons is offered at the start of seat 0's round");
  return await playOccupation(ctx, cardId);
}

// E159 とセットアップ職業を席0の通常手番で順にプレイする。
async function playE159AndSetup(ctx, view) {
  let cur = await playOpeningOccupation(ctx, ctx.view, SETUP);
  cur = await playOpeningOccupation(ctx, cur, "E159");
  return cur;
}

// 通常の14ラウンド対局を席0〜3すべて待機スペースで回す。
//   onFeeding(feedingView, harvestNo)  — 給餌ビュー直前（支払い前）
//   onAfterHarvest(afterView, harvestNo, foodBefore) — 給餌完了直後
// 戻り値は {view: 終局ビュー, harvests: 収穫回数}。
async function driveFullGame(api, view, onFeeding, onAfterHarvest) {
  if (typeof onAfterHarvest !== "function") onAfterHarvest = () => {};
  let cur = view;
  let harvests = 0;
  while (!cur.public.finished) {
    if (cur.decision) throw new Error(`unexpected decision ${cur.decision.type}`);
    if (cur.harvest) {
      if (cur.harvest.phase === "feeding") {
        harvests++;
        onFeeding(cur, harvests);
      }
      const foodBefore = cur.harvest.phase === "feeding" ? owner(cur).supply.food : null;
      cur = await finishHarvest(api, cur);
      onAfterHarvest(cur, harvests, foodBefore);
      continue;
    }
    const action = idle(cur);
    assert.ok(action, `no legal action at round ${cur.public.round}`);
    cur = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
  }
  return {view: cur, harvests};
}

test("E159: 4-player game — feeding discount applies at every harvest (adults 2 -> 1, newborns 1 -> 0)", {
  timeout: 360000,
}, async t => {
  const ctx = await start(t, {
    players: 4,
    cardIds: ["E159", SETUP],
    definitions: {[SETUP]: SETUP_DEF},
  });
  const {api, errors} = ctx;

  let view = await playE159AndSetup(ctx, ctx.view);
  assert.ok(owner(view).played_cards.includes("E159"), "E159 is played through the normal UI");
  assert.equal(owner(view).feeding_discount_per_person, 1,
    "playing E159 accumulates the per-person feeding discount");

  let firstHarvestAdults = null;
  let lastAdults = null;
  const {harvests} = await driveFullGame(api, view,
    (feedingView, harvestNo) => {
      const me = owner(feedingView);
      const adults = me.family - me.newborns;
      lastAdults = adults;
      if (harvestNo === 1) firstHarvestAdults = adults;
      assert.equal(feedingView.feeding_hints.owed_food, adults,
        `harvest #${harvestNo}: each adult needs 1 food and each newborn 0 with E159 ` +
        `(adults 2 -> 1, newborns 1 -> 0): owed=${feedingView.feeding_hints.owed_food} ` +
        `adults=${adults} newborns=${me.newborns}`);
    },
    (afterView, harvestNo, foodBefore) => {
      if (foodBefore === null || lastAdults === null) return;
      const fed = owner(afterView);
      assert.equal(fed.begging, 0, `harvest #${harvestNo}: no begging card debt when the reduced need is covered`);
      assert.equal(fed.supply.food, foodBefore - lastAdults,
        `harvest #${harvestNo}: exactly the discounted amount is paid`);
      lastAdults = null;
    },
  );
  assert.equal(harvests, 6, "a 14-round game has six harvests");
  assert.ok(firstHarvestAdults !== null, "at least one harvest feeding was observed");

  // 最初の収穫で保存・再演：E159 と割引が維持され、再セーブはバイト同一（決定性）。
  const saved = (await ctx.api("/api/save", {})).save_text;
  const reloaded = await loadSaveText(ctx, saved);
  assert.ok(reloaded.public.players[0].played_cards.includes("E159"), "E159 survives save/replay");
  assert.equal(reloaded.public.players[0].feeding_discount_per_person, 1,
    "the feeding discount survives save/replay");
  assert.equal((await ctx.api("/api/save", {})).save_text, saved,
    "re-saving after replay is byte-identical");

  // 終局でも割引が失われていないこと（恒続効果）。
  const finalSaved = (await ctx.api("/api/save", {})).save_text;
  const finalReloaded = await loadSaveText(ctx, finalSaved);
  assert.equal(finalReloaded.public.players[0].feeding_discount_per_person, 1,
    "the feeding discount survives to the end of the game through save/replay");
  assert.deepEqual(errors, []);
});

test("E159: control — without the card adults need 2 food and newborns 1 at every harvest", {
  timeout: 360000,
}, async t => {
  const ctx = await start(t, {
    players: 4,
    cardIds: [SETUP],
    definitions: {[SETUP]: SETUP_DEF},
  });
  const {api, errors} = ctx;

  let view = await playOpeningOccupation(ctx, ctx.view, SETUP);

  let harvests = 0;
  await driveFullGame(api, view,
    (feedingView) => {
      harvests++;
      const me = owner(feedingView);
      const adults = me.family - me.newborns;
      assert.equal(feedingView.feeding_hints.owed_food, adults * 2 + me.newborns,
        `control: harvest #${harvests} without E159: adults need 2 food and newborns need 1 ` +
        `(owed=${feedingView.feeding_hints.owed_food} adults=${adults} newborns=${me.newborns})`);
    },
  );
  assert.equal(harvests, 6, "a 14-round game has six harvests");
  assert.deepEqual(errors, []);
});

test("E159: 4-player game — end game family members are worth 2 points each", {
  timeout: 360000,
}, async t => {
  const ctx = await start(t, {
    players: 4,
    cardIds: ["E159", SETUP],
    definitions: {[SETUP]: SETUP_DEF},
  });
  const {api, errors} = ctx;

  let view = await playE159AndSetup(ctx, ctx.view);
  assert.ok(owner(view).played_cards.includes("E159"));

  // 全席を待機スペースで回し、収穫は共通の給餌方針で処理して通常の
  // 14ラウンド対局を終局まで完走させる。
  view = await driveUntil(api, view, v => v.public.finished, idle, 2500);
  assert.equal(view.public.finished, true, "the ordinary game reaches the end of round 14");
  assert.equal(view.public.round, 14);

  const me = owner(view);
  const family = me.family;
  const score = view.standings.scores.find(entry => entry.player_id === 0);
  assert.ok(score, "seat 0 has a standing");
  assert.equal(score.categories["family"], family * 3,
    "the family category stays at the standard 3 points per member");
  assert.equal(score.categories["card_bonus"], -family,
    "E159 contributes minus 1 point per family member to card_bonus");
  assert.equal(score.categories["family"] + score.categories["card_bonus"], 2 * family,
    "net family worth is exactly 2 points per member");
  assert.ok(score.categories["family"] + score.categories["card_bonus"] >= 0,
    "the family contribution is never a negative-points category (C135 interplay)");
  assert.deepEqual(errors, []);
});
