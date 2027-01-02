"use strict";

// E015 釘入れかご (Nail Basket) genuine Web verification (Issue #3912, #4265, #3968).
// Printed card (data/bga-card-base-ledger.csv, E015; also
// https://agricola.cloudfree.jp/?p=2738): "木材の累積スペースを使うたびに、
// あなたのストックからそのスペースに石1を置いて(次に使用したプレイヤーが得る)
// 「柵の建設」アクションを行うことができる。"
// The stone is paid from the OWNER's supply onto the USED wood accumulation
// space (Forest / Copse / Grove), and the granted action is the ordinary
// Build Fences action at its normal cost. No stone or fence moves on decline,
// stone shortage, or an invalid fence plan.
const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  BASE, finishHarvest, loadSaveText, playMinor, playOccupation,
  safe, setupOccupation, start,
} = require("./support/verify-batch7.cjs");
const {
  client, definitionMap, makeSet, openBrowser,
} = require("./optional-choice-helpers.cjs");

const CARD = "E015";
const WOOD_SPACE = "forest";
const HARVEST_ROUNDS = [4, 7, 9, 11, 13, 14];
// Ordinary non-wood accumulation / food spaces with no follow-up choices
// (farmland is excluded because it requires explicit plow details).
const IDLE = ["clay_pit", "reed_bank", "hollow", "fishing", "grain_seeds", "day_laborer"];
const owner = v => v.public.players[0];
const cpu = v => v.public.players[1];
const extraStone = (v, space = WOOD_SPACE) =>
  v.public.space_extra_goods?.[space]?.stone ?? 0;

function quiet(view) {
  const space = IDLE.find(id => view.legal.includes(id));
  return space ? [space, "None"] : null;
}

async function uiPost(ctx, route, action) {
  const result = await ctx.uiPost(route, action);
  assert.equal(result.ok, true, result.text.slice(0, 400));
  return result.view;
}

async function saveText(ctx) {
  const saved = await ctx.api("/api/save", {});
  assert.equal(typeof saved.save_text, "string");
  return saved.save_text;
}

async function saveAndReplay(ctx) {
  const saved = await saveText(ctx);
  const loaded = await loadSaveText(ctx, saved);
  assert.equal(await saveText(ctx), saved, "save -> load -> replay must be identical");
  return loaded;
}

async function state(ctx) {
  const response = await ctx.page.request.get(new URL("/api/state", BASE).href);
  assert.equal(response.ok(), true);
  return response.json();
}

async function until(ctx, done, choose = quiet, maxSteps = 400) {
  let view = await state(ctx);
  for (let step = 0; step < maxSteps; step++) {
    if (view.harvest) {
      view = await finishHarvest(ctx.api, view);
      continue;
    }
    assert.equal(view.decision, null,
      `unexpected decision ${view.decision?.type} during setup`);
    assert.equal(view.public.finished, false, "game finished before reaching setup state");
    if (done(view)) {
      ctx.view = view;
      return view;
    }
    const action = choose(view);
    assert.ok(action, `no setup action at round ${view.public.round}`);
    view = await ctx.api("/api/play", {space: action[0], detail: action[1]});
  }
  throw new Error("did not reach the requested E015 setup state");
}

// Deal the real E015 definition plus a controlled resource occupation into
// the human hand. When `wantStartPlayer === 1`, seat 1 acts first each round
// (`start_round` sets active_player = start_player), so seat 0 places the
// round's final worker and can stage the E015 offer before harvest.
async function deal(t, withStone, wantStartPlayer) {
  const setup = setupOccupation("E2E_SETUP_E015", {
    wood: 6, reed: 1, food: 30, ...(withStone ? {stone: 1} : {}),
  });
  const definitions = {"E2E_SETUP_E015": setup};
  let context;
  if (wantStartPlayer === undefined) {
    context = await start(t, {
      players: 2, cardIds: [CARD, "E2E_SETUP_E015"], definitions,
    });
  } else {
    const {page, errors} = await openBrowser(t, {deferLoad: true});
    const ui = client(page);
    const {api} = ui;
    const defs = await definitionMap(page, 2);
    const real = [CARD, "E2E_SETUP_E015"].map(id => defs[id] ?? definitions[id]);
    const fillers = kind => Array.from({length: 14}, (_, index) => ({
      id: `E2E_${kind}_${index}`, kind, cost: [], points: 0,
      effects: [{Prerequisite: {rule: {minimum_round: 14}}}],
    }));
    const base = [...fillers("occupation"), ...fillers("minor_improvement")];
    let dealt = null;
    for (let seed = 1; seed <= 96 && !dealt; seed++) {
      const trial = await api("/api/new", {players: 2, seed, budget: 1,
        card_set: {definitions: base}});
      if (trial.public.start_player !== wantStartPlayer) continue;
      const replace = new Map();
      for (const kind of ["occupation", "minor_improvement"]) {
        const wanted = real.filter(card => card.kind === kind);
        const slots = trial.hand.filter(id => id.startsWith(`E2E_${kind}_`))
          .slice(0, wanted.length);
        if (slots.length < wanted.length) break;
        slots.forEach((slot, index) => replace.set(slot, wanted[index]));
      }
      if (replace.size !== real.length) continue;
      const withCards = base.map(card => replace.get(card.id) ?? card);
      const candidate = await api("/api/new", {players: 2, seed, budget: 1,
        card_set: {definitions: withCards}});
      if (real.every(card => candidate.hand.includes(card.id))) dealt = candidate;
    }
    assert.ok(dealt, `could not deal E015 with start_player ${wantStartPlayer}`);
    await ui.reload();
    context = {page, errors, ...ui, view: dealt};
  }
  let view = await playOccupation(context, "E2E_SETUP_E015");
  context.view = view;
  // Playing a minor on Meeting Place makes the actor the starting player, so
  // when a specific starting seat is required, play E015 on the revealed
  // Major/Minor Improvement space instead: that keeps start_player unchanged.
  const minorSpace = wantStartPlayer === undefined ? "meeting_place" : "major_improvement";
  view = await until(context,
    v => v.legal.includes(minorSpace) && v.public.active_player === 0 &&
      v.hand.includes(CARD),
    quiet);
  view = await playMinor(context, CARD, minorSpace);
  assert.ok(owner(view).played_cards.includes(CARD));
  assert.equal(view.decision, null, "playing E015 raises no decision by itself");
  context.view = view;
  return context;
}

async function rejectDecision(ctx, payload, before) {
  const response = await ctx.page.request.post(new URL("/api/decision", BASE).href, {
    headers: {"content-type": "application/json"},
    data: payload,
  });
  assert.equal(response.ok(), false, `must reject ${JSON.stringify(payload)}`);
  assert.equal(await saveText(ctx), before,
    `rejected ${JSON.stringify(payload)} must change nothing`);
}

test("E015: owner-only stone deposit, normal-cost fencing, negative inputs, save/replay and next visitor receipt", {
  timeout: 300000,
}, async t => {
  const ctx = await deal(t, true);
  const {api, errors, page} = ctx;
  // Use Forest as seat 0's FIRST worker of a round, so the stone stays on
  // the space for a subsequent visitor instead of vanishing at harvest.
  await until(ctx,
    v => v.legal.includes(WOOD_SPACE) && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.harvest,
    quiet);
  const before = owner(ctx.view);
  const gainedWood = ctx.view.public.accumulations?.[WOOD_SPACE] ?? 0;
  assert.ok(gainedWood > 0, "real Forest accumulation must hold wood");
  assert.equal(before.supply.stone, 1);
  assert.equal(extraStone(ctx.view), 0);
  assert.equal(before.pastures.length, 0);

  await ctx.reload();
  await ctx.openSpace(WOOD_SPACE);
  let offer = await uiPost(ctx, "/api/play", () => page.locator("#confirm").click());
  assert.equal(offer.decision?.type, "e015_fences");
  assert.equal(offer.decision.source_card, CARD);
  assert.equal(offer.decision.cancellable, false);
  assert.equal(offer.harvest, null);
  assert.match(await page.locator("#notice").textContent(), /釘入れかご.*石材1/);
  assert.equal(await page.locator("#e015FencesDecision").isVisible(), true);
  // The quote uses the normal Build Fences cost AFTER the printed stone.
  assert.ok(offer.decision.hints.proposals.some(p =>
    JSON.stringify(p.pastures) === "[[6]]" && p.cost_wood === 4),
    "interior cell 6 must be quoted at the ordinary 4-wood price");
  assert.equal(owner(offer).supply.stone, before.supply.stone,
    "the stone is not paid while the choice is pending");
  assert.equal(owner(offer).supply.wood, before.supply.wood + gainedWood);
  assert.equal(extraStone(offer), 0);

  const id = offer.decision.decision_id;
  const raw = await saveText(ctx);
  for (const bad of [
    {decision_id: id + 1, detail: {Fence: {pastures: [[6]]}}},
    {decision_id: id, detail: "None"},
    {decision_id: id, detail: {Fence: {pastures: [[0]]}}},
    {decision_id: id, detail: {Fence: {pastures: [[99]]}}},
    {decision_id: id, detail: null, stone: 0},
  ]) {
    await rejectDecision(ctx, bad, raw);
  }
  const current = await (await page.request.get(new URL("/api/state", BASE).href)).json();
  assert.deepEqual(offer.decision, current.decision);

  // Save/restore while the E015 choice is pending.
  const waiting = await saveAndReplay(ctx);
  assert.deepEqual(waiting.decision, offer.decision);
  assert.equal(await page.locator("#e015FencesDecision").isVisible(), true);

  // Accept through the real browser fence editor.
  await page.locator("#e015FencesDecision").click();
  await page.locator("#pastures").fill("6");
  const accepted = await uiPost(ctx, "/api/decision", () => page.locator("#confirm").click());
  assert.equal(accepted.decision, null);
  const payer = owner(accepted);
  assert.equal(payer.supply.stone, before.supply.stone - 1,
    "only the E015 owner pays exactly 1 stone");
  assert.equal(payer.supply.wood, before.supply.wood + gainedWood - 4,
    "the granted Build Fences action pays its normal 4 wood");
  assert.equal(payer.pastures.length, 1);
  assert.deepEqual(payer.pastures[0].cells, [6]);
  assert.equal(extraStone(accepted), 1,
    "the paid stone waits on the used Forest space");
  assert.equal(cpu(accepted).supply.stone, 0, "the other seat pays nothing");
  const afterAccept = await saveAndReplay(ctx);
  assert.deepEqual(afterAccept.public, accepted.public);

  // Continue genuine play without taking Forest ourselves until the next
  // visitor collects the stone from the space.
  let collector = null;
  let view = afterAccept;
  for (let step = 0; step < 120 && extraStone(view) === 1 && !view.public.finished; step++) {
    const beforeStone = [owner(view).supply.stone, cpu(view).supply.stone];
    const beforeWood = [owner(view).supply.wood, cpu(view).supply.wood];
    const action = quiet(view);
    assert.ok(action, "an ordinary non-wood space must remain available");
    const next = await api("/api/play", {space: action[0], detail: action[1]});
    if (extraStone(next) === 0) {
      const stones = [owner(next).supply.stone, cpu(next).supply.stone];
      const seat = stones.findIndex((n, i) => n === beforeStone[i] + 1);
      assert.notEqual(seat, -1, "the visitor must receive the stone from the space");
      assert.ok(owner(next).supply.wood >= beforeWood[0]);
      collector = seat;
      view = next;
      break;
    }
    view = next;
  }
  if (collector === null && extraStone(view) === 1) {
    // No CPU seat visited Forest before the game ended: the owner's own next
    // Forest use still exercises the "next visitor receives the stone" rule.
    const stoneBeforeSelf = owner(view).supply.stone;
    const next = await api("/api/play", {space: WOOD_SPACE, detail: "None"});
    assert.equal(extraStone(next), 0);
    assert.equal(owner(next).supply.stone, stoneBeforeSelf + 1);
    collector = 0;
    view = next;
  }
  assert.ok(collector !== null, "a subsequent visitor must take the Forest stone");
  assert.equal(extraStone(view), 0);
  if (collector === 1) {
    assert.equal(view.public.players[1].supply.stone, 1);
  }
  const replayed = await saveAndReplay(ctx);
  assert.deepEqual(replayed.public, view.public);
  assert.deepEqual(errors, []);
});

test("E015: decline leaves board untouched, stone shortage never offers, final worker precedes harvest", {
  timeout: 300000,
}, async t => {
  // 1) Decline on a genuine owner Forest use, then verify the final-worker
  //    staged choice right before harvest (with cancel + feeding preview).
  //    start_player=1 makes the human seat 0 the last worker of each round.
  const ctx = await deal(t, true, 1);
  assert.equal(ctx.view.public.start_player, 1);
  const {api, errors, page} = ctx;
  await until(ctx,
    v => v.legal.includes(WOOD_SPACE) && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.harvest,
    quiet);
  const before = owner(ctx.view);
  const gainedWood = ctx.view.public.accumulations?.[WOOD_SPACE] ?? 0;
  await ctx.reload();
  await ctx.openSpace(WOOD_SPACE);
  let offer = await uiPost(ctx, "/api/play", () => page.locator("#confirm").click());
  assert.equal(offer.decision?.type, "e015_fences");
  const declined = await uiPost(ctx, "/api/decision", () => page.locator("#actions")
    .getByRole("button", {name: "辞退する", exact: true}).click());
  assert.equal(declined.decision, null);
  assert.equal(owner(declined).supply.stone, before.supply.stone,
    "decline must not spend the stone");
  assert.equal(owner(declined).supply.wood, before.supply.wood + gainedWood,
    "decline must not pay for a fence");
  assert.equal(owner(declined).pastures.length, 0);
  assert.equal(extraStone(declined), 0);
  assert.deepEqual((await saveAndReplay(ctx)).public, declined.public);

  // Reach the harvest round and stage E015 as the last worker of the round.
  // Starting seat is 1, so seat 0 acts last: one worker remains for seat 0
  // and seat 1's quota is already complete.
  await until(ctx, v => {
    const q = v.public.work_quota, p = v.public.workers_placed;
    return HARVEST_ROUNDS.includes(v.public.round) && v.public.active_player === 0 &&
      p[0] + 1 === q[0] && p[1] === q[1] &&
      v.legal.includes(WOOD_SPACE) && v.decision === null && v.harvest === null;
  }, quiet, 600);
  assert.equal(HARVEST_ROUNDS.includes(ctx.view.public.round), true);
  const finalBefore = owner(ctx.view);
  const finalGain = ctx.view.public.accumulations?.[WOOD_SPACE] ?? 0;
  const preFinal = await state(ctx);
  await ctx.reload();
  await ctx.openSpace(WOOD_SPACE);
  const staged = await uiPost(ctx, "/api/play", () => page.locator("#confirm").click());
  assert.equal(staged.decision?.type, "e015_fences");
  assert.equal(staged.decision.cancellable, true,
    "the final-worker E015 choice must be cancellable before harvest");
  assert.equal(staged.harvest, null, "E015 must precede the manual harvest");
  assert.equal(await page.locator("#saveGame").isDisabled(), true);
  const id = staged.decision.decision_id;
  const blocked = await page.request.post(new URL("/api/save", BASE).href, {data: {}});
  assert.equal(blocked.status(), 400);

  // Cancel restores the exact pre-action state.
  const cancelled = await uiPost(ctx, "/api/decision", () => page.locator("#actions")
    .getByRole("button", {name: "この手を取り消す", exact: true}).click());
  assert.deepEqual(cancelled.public, preFinal.public);
  assert.equal(cancelled.decision, null);
  assert.equal(cancelled.harvest, null);

  // Re-play the final worker and accept before harvest.
  await ctx.reload();
  await ctx.openSpace(WOOD_SPACE);
  const again = await uiPost(ctx, "/api/play", () => page.locator("#confirm").click());
  assert.equal(again.decision?.type, "e015_fences");
  assert.notEqual(again.decision.decision_id, id);
  await page.locator("#e015FencesDecision").click();
  await page.locator("#pastures").fill("6");
  const accepted = await uiPost(ctx, "/api/decision", () => page.locator("#confirm").click());
  assert.equal(accepted.harvest?.phase, "feeding",
    "harvest feeding follows the resolved final-worker E015 choice");
  assert.equal(accepted.harvest.preview.players[0].supply.stone,
    finalBefore.supply.stone - 1);
  assert.equal(accepted.harvest.preview.players[0].pastures.length, 1);
  assert.equal(accepted.harvest.preview.space_extra_goods?.[WOOD_SPACE]?.stone, 1);
  assert.equal(owner(staged).supply.wood, finalBefore.supply.wood + finalGain,
    `final Forest gain mismatch: before=${finalBefore.supply.wood}, pile=${finalGain}, staged=${owner(staged).supply.wood}`);
  assert.equal(owner(accepted).supply.wood, owner(staged).supply.wood - 4,
    `normal 4-wood fence cost: staged=${owner(staged).supply.wood}, accepted=${owner(accepted).supply.wood}`);
  assert.equal(extraStone(accepted), 1);
  await finishHarvest(api, accepted);
  const replayed = await saveAndReplay(ctx);
  assert.equal(replayed.public.players[0].pastures.length, 1);
  assert.deepEqual(errors, []);

  // 2) Stone shortage: a real legal game with 0 stone never offers E015 and
  //    leaves wood, stone, fences and the space ledger untouched.
  const poor = await deal(t, false);
  assert.equal(owner(poor.view).supply.stone, 0, "controlled no-stone owner");
  await until(poor,
    v => v.legal.includes(WOOD_SPACE) && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.harvest,
    quiet);
  const poorBefore = owner(poor.view);
  const poorGain = poor.view.public.accumulations?.[WOOD_SPACE] ?? 0;
  const used = await poor.api("/api/play", {space: WOOD_SPACE, detail: "None"});
  assert.equal(used.decision, null, "0 stone must not open the E015 offer");
  assert.equal(owner(used).supply.stone, 0);
  assert.equal(owner(used).supply.wood, poorBefore.supply.wood + poorGain);
  assert.equal(owner(used).pastures.length, 0);
  assert.equal(extraStone(used), 0);
  assert.deepEqual((await saveAndReplay(poor)).public, used.public);
  assert.deepEqual(poor.errors, []);
});
