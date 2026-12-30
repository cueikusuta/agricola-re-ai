"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation} = require("./support/verify.cjs");
const {drive, finishHarvestApi, idleAction, playOccupation, readSave, saveReload, start} = require("./support/verify-batch2.cjs");

const ACCUM_SPACES = ["forest", "clay_pit", "reed_bank", "fishing", "copse", "grove", "hollow", "western_quarry", "eastern_quarry"];

async function openCuratorOffer(t) {
  const setup = setupOccupation("E2E_SETUP_A100", {wood: 24, clay: 8, reed: 10, stone: 4, food: 30});
  const ctx = await start(t, {cardIds: ["A100", "E2E_SETUP_A100"], definitions: {E2E_SETUP_A100: setup}});
  const {api, reload} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A100");

  view = await drive(api, view,
    v => v.legal.includes("farm_expansion") && !v.decision,
    v => idleAction(v));
  const cell = view.public.players[0].farm.findIndex(c => c.tile === "Empty" && !c.stable);
  view = await api("/api/play", {space: "farm_expansion", detail: {Build: {rooms: [cell], stables: []}}});
  assert.equal(view.public.players[0].farm.filter(c => c.tile === "Room").length, 3, "a third room was built");

  view = await drive(api, view,
    v => v.legal.includes("family_growth_with_room") && !v.decision,
    v => idleAction(v));
  view = await api("/api/play", {space: "family_growth_with_room", detail: "None"});
  assert.equal(view.public.players[0].family, 3, "the family grew to 3");

  view = await drive(api, view,
    v => v.legal.includes("lessons") && !v.decision,
    v => idleAction(v));
  await reload();
  view = await playOccupation(ctx, "A100");
  assert.ok(view.public.players[0].played_cards.includes("A100"));

  let offer = null;
  for (let guard = 0; guard < 400; guard++) {
    if (view.decision) {
      if (view.decision.type === "curator") { offer = view; break; }
      throw new Error(`unexpected decision ${view.decision.type}`);
    }
    if (view.harvest) { view = await finishHarvestApi(api, view); continue; }
    assert.equal(view.public.finished, false, "the game is still running");
    const spare = ACCUM_SPACES.find(space => view.legal.includes(space));
    const action = spare ? [spare, "None"] : idleAction(view);
    assert.ok(action, `no legal action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
  }
  assert.ok(offer, "A100 offers the 1-food bonus point at returning home");
  assert.equal(offer.public.workers_placed[0], 3, "all three own workers were placed this round");

  const save = await readSave(ctx);
  const history = save.game.public.round_placement_history.records.filter(record => record.player === 0);
  assert.equal(history.length, 3, "the official action history lists three own placements this round");
  for (const record of history) {
    assert.ok(ACCUM_SPACES.includes(record.space),
      `the own worker on ${record.space} returned from an accumulation space`);
  }
  return {ctx, offer};
}

async function decide(ctx, label) {
  const {page} = ctx;
  await ctx.reload();
  const decided = await ctx.uiPost("/api/decision",
    () => page.getByRole("button", {name: label, exact: true}).click());
  assert.equal(decided.ok, true, decided.text);
  return decided.view;
}

test("A100: Curator offers 1 bonus point for 1 food when 3+ workers return from accumulation spaces", {
  timeout: 300000,
}, async t => {
  const {ctx, offer} = await openCuratorOffer(t);
  const {errors} = ctx;
  const beforeAccept = offer.public.players[0];
  const beforeScore = offer.standings.scores[0].categories.bonus_points ?? 0;
  assert.equal(offer.standings.scores[0].categories.card_bonus ?? 0, 0);

  const view = await decide(ctx, "食料1を支払う");
  const after = view.public.players[0];
  assert.equal(after.supply.food, beforeAccept.supply.food - 1, "Curator costs 1 food");
  assert.equal(view.standings.scores[0].categories.bonus_points ?? 0, beforeScore + 1,
    "Curator adds 1 bonus point");
  assert.equal(view.standings.scores[0].total, offer.standings.scores[0].total + 1,
    "the total score rises by 1");
  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.players[0].supply.food, after.supply.food);
    assert.equal(loaded.standings.scores[0].categories.bonus_points ?? 0, beforeScore + 1);
    assert.ok(loaded.public.players[0].played_cards.includes("A100"));
  });
  assert.deepEqual(errors, []);
});

test("A100: declining the Curator payment keeps the food and gives no bonus point", {
  timeout: 300000,
}, async t => {
  const {ctx, offer} = await openCuratorOffer(t);
  const {errors} = ctx;
  const beforeAccept = offer.public.players[0];
  const beforeScore = offer.standings.scores[0].categories.bonus_points ?? 0;

  const view = await decide(ctx, "辞退する");
  const after = view.public.players[0];
  assert.equal(after.supply.food, beforeAccept.supply.food, "declining spends no food");
  assert.equal(view.standings.scores[0].categories.bonus_points ?? 0, beforeScore,
    "declining gives no bonus point");
  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.players[0].supply.food, after.supply.food);
    assert.equal(loaded.standings.scores[0].categories.bonus_points ?? 0, beforeScore);
  });
  assert.deepEqual(errors, []);
});
