"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, idle, loadSaveText, playOccupation, start,
} = require("./support/verify-batch7.cjs");

// E2E_SETUP_E159: 無コストの受動職業。E159 自体も無料なので、席0が
// プレイした直後に食料・木・葦を得て、部屋増築の材料に充てる。得点
// や判定効果は持たず、終局得点にも寄与しない。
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

// 収穫ビューは driveUntil が自動完了させるため、第1収穫の feeding ビュー
// で止める独自ドライブ（give-up 前に終局したら失敗）。
async function driveToFirstFeeding(api, view, done = v => Boolean(v.harvest && v.harvest.phase === "feeding"), choose = idle) {
  let cur = view;
  for (let step = 0; step < 1200; step++) {
    if (cur.public.finished) throw new Error("game finished before the first harvest feeding");
    if (cur.decision) throw new Error(`unexpected decision ${cur.decision.type} before the first harvest`);
    if (done(cur)) return cur;
    if (cur.harvest) {
      cur = await finishHarvest(api, cur);
      continue;
    }
    const action = choose(cur);
    assert.ok(action, `no legal action at round ${cur.public.round}`);
    cur = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
  }
  throw new Error("the first harvest feeding was not reached within the step budget");
}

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

test("E159: 4-player game — first harvest feeding costs 1 food per adult (2 -> 1)", {
  timeout: 300000,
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

  view = await driveToFirstFeeding(api, view);
  const me = owner(view);
  assert.equal(me.newborns, 0, "no newborn yet at the first harvest");
  assert.equal(view.feeding_hints.owed_food, me.family,
    "each adult needs 1 food with E159 (2 -> 1): owed equals the adult family size");

  const foodBefore = me.supply.food;
  view = await finishHarvest(api, view);
  const fed = owner(view);
  assert.equal(fed.begging, 0, "the reduced need is covered, no begging card debt");
  assert.equal(fed.supply.food, foodBefore - me.family, "exactly the discounted amount is paid");

  const saved = (await ctx.api("/api/save", {})).save_text;
  const reloaded = await loadSaveText(ctx, saved);
  assert.ok(reloaded.public.players[0].played_cards.includes("E159"), "E159 survives save/replay");
  assert.equal(reloaded.public.players[0].feeding_discount_per_person, 1,
    "the feeding discount survives save/replay");
  assert.equal((await ctx.api("/api/save", {})).save_text, saved, "re-saving after replay is byte-identical");
  assert.deepEqual(errors, []);
});

test("E159: 4-player game — a newborn costs 0 food at harvest feeding (1 -> 0)", {
  timeout: 300000,
}, async t => {
  const ctx = await start(t, {
    players: 4,
    cardIds: ["E159", SETUP],
    definitions: {[SETUP]: SETUP_DEF},
  });
  const {api, errors} = ctx;

  let view = await playE159AndSetup(ctx, ctx.view);
  assert.ok(owner(view).played_cards.includes("E159"));

  // 席0だけを操作：部屋を増築したら家族増加で新生児を迎える。
  // family_growth_with_room はラウンド5〜7（ステージ2）に公開され、
  // 建てた部屋に空きがあるときだけ合法になる。
  const steer = view => {
    if (view.public.active_player !== 0) return idle(view);
    const me = owner(view);
    const hints = view.detail_hints?.farm_expansion;
    const roomCells = hints?.room_cells ?? [];
    t.diagnostic(
      `E159-newborn steer: round=${view.public.round} active=0 family=${me.family} newborns=${me.newborns} ` +
      `wood=${me.supply.wood} reed=${me.supply.reed} fgwr=${view.legal.includes("family_growth_with_room")} ` +
      `farmExpansion=${view.legal.includes("farm_expansion")} roomCells=${roomCells.length}`,
    );
    if (view.legal.includes("family_growth_with_room")) {
      return ["family_growth_with_room", "None"];
    }
    if (view.legal.includes("farm_expansion") && me.supply.wood >= 5 && me.supply.reed >= 2 &&
        roomCells.length > 0) {
      return ["farm_expansion", {Build: {rooms: [roomCells[0]], stables: []}}];
    }
    return idle(view);
  };

  view = await driveToFirstFeeding(api, view,
    v => v.harvest && v.harvest.phase === "feeding" && owner(v).newborns > 0,
    steer);
  assert.ok(view.harvest && owner(view).newborns > 0,
    "a newborn joins the family before a harvest feeding in ordinary play");
  const me = owner(view);
  const adults = me.family - me.newborns;
  assert.equal(view.feeding_hints.owed_food, adults,
    "each adult needs 1 food and each newborn 0 with E159 (adults 2 -> 1, newborns 1 -> 0): " +
    `owed=${view.feeding_hints.owed_food} adults=${adults} newborns=${me.newborns}`);

  const foodBefore = me.supply.food;
  view = await finishHarvest(api, view);
  assert.equal(owner(view).begging, 0, "no begging card debt");
  assert.equal(owner(view).supply.food, foodBefore - adults, "only the adults' food is paid");
  assert.deepEqual(errors, []);
});

test("E159: control — without the card a newborn still costs 1 food", {
  timeout: 300000,
}, async t => {
  const ctx = await start(t, {
    players: 4,
    cardIds: [SETUP],
    definitions: {[SETUP]: SETUP_DEF},
  });
  const {api, errors} = ctx;

  let view = await playOpeningOccupation(ctx, ctx.view, SETUP);

  // コントロール：E159 なし。部屋増築→家族増加で新生児を迎え、
  // 割引なしの給餌額（成人2＋新生児1）を確認する。
  const steerCtrl = view => {
    if (view.public.active_player !== 0) return idle(view);
    const me = owner(view);
    const hints = view.detail_hints?.farm_expansion;
    const roomCells = hints?.room_cells ?? [];
    t.diagnostic(
      `E159-control steer: round=${view.public.round} active=0 family=${me.family} newborns=${me.newborns} ` +
      `wood=${me.supply.wood} reed=${me.supply.reed} fgwr=${view.legal.includes("family_growth_with_room")} ` +
      `farmExpansion=${view.legal.includes("farm_expansion")} roomCells=${roomCells.length}`,
    );
    if (view.legal.includes("family_growth_with_room")) {
      return ["family_growth_with_room", "None"];
    }
    if (view.legal.includes("farm_expansion") && me.supply.wood >= 5 && me.supply.reed >= 2 &&
        roomCells.length > 0) {
      return ["farm_expansion", {Build: {rooms: [roomCells[0]], stables: []}}];
    }
    return idle(view);
  };

  view = await driveToFirstFeeding(api, view,
    v => v.harvest && v.harvest.phase === "feeding" && owner(v).newborns > 0,
    steerCtrl);
  assert.ok(view.harvest && owner(view).newborns > 0,
    "control: a newborn joins before a harvest feeding");
  const me = owner(view);
  const adults = me.family - me.newborns;
  assert.equal(view.feeding_hints.owed_food, adults * 2 + me.newborns,
    "control: without E159 adults need 2 and newborns need 1 (owed is the undiscounted amount)");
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
