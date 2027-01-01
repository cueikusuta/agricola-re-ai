"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  BASE, driveUntil, idle, playMinor, playOccupation, readSave, richOccupation, saveReload, start,
} = require("./support/verify-batch24.cjs");

const owner = view => view.public.players[0];
const setupIds = ["E2E_SETUP_E062_A", "E2E_SETUP_E062_B", "E2E_SETUP_E062_C"];

// E062 発酵生地 (Sour Dough): free minor improvement, prerequisite 3 occupations
// and 1 baking improvement, 1 printed point. Once per round, if every player
// still has an unplaced person, may skip placing a person and take a Bake Bread
// action instead.
test("E062: choose a partial bake, skip a placement, continue CPU and replay", {
  timeout: 300000,
}, async t => {
  const definitions = Object.fromEntries(setupIds.map(id => [id, richOccupation(id)]));
  const ctx = await start(t, {
    players: 2,
    cardIds: ["E062", ...setupIds],
    definitions,
  });
  const {api, page, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && v.hand.includes(setupIds[0]),
    idle, 400);
  for (const id of setupIds) {
    view = await driveUntil(api, view,
      v => v.legal.includes("lessons") && v.public.active_player === 0 &&
        !v.decision && !v.harvest && v.hand.includes(id),
      idle, 700);
    view = await playOccupation(ctx, id);
  }
  view = await driveUntil(api, view,
    v => v.legal.includes("major_improvement") && v.public.active_player === 0 &&
      !v.decision && !v.harvest &&
      v.public.workers_placed[0] < v.public.work_quota[0],
    idle, 700);
  await ctx.reload();
  await ctx.openSpace("major_improvement");
  await page.locator("#buyKind").selectOption("major");
  await page.locator("#buy").selectOption("fireplace2");
  const bought = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(bought.ok, true, bought.text);
  view = bought.view;

  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      !v.decision && !v.harvest && v.hand.includes("E062"),
    idle, 700);
  view = await playMinor(ctx, "E062");
  assert.ok(owner(view).played_cards.includes("E062"));
  assert.equal(view.standings.scores[0].categories.cards, 1, "printed 1 point");

  // Reach the owner's first placement in a subsequent round; every seat
  // has two unplaced persons, so one remains even after the CPU move.
  const playedRound = view.public.round;
  const quiet = v => v.legal.includes("meeting_place") ? ["meeting_place", "None"] : idle(v);
  view = await driveUntil(api, view, v =>
    v.public.round > playedRound && v.public.active_player === 0 && !v.harvest && !v.decision &&
    v.public.workers_placed.every(n => n === 0) &&
    owner(v).supply.grain >= 2, quiet, 700);
  assert.equal(view.public.finished, false, "reach a real eligible turn");
  const sources = view.free_action_hints?.e062_bake_sources;
  assert.ok(sources?.some(s => s.source.major === "fireplace2"), "owned paid oven is offered");
  const bakeAction = grain => ({CardAnytime: {card_id: "E062", effect_index: 0,
    payload: {action_detail: {BakeWithSources: {baking: [{source: {major: "fireplace2"}, grain}]}}}}});
  const before = view.public, stock = owner(view).supply, round = before.round;
  const saved = await readSave(ctx);
  const excessive = bakeAction(stock.grain + 1);
  assert.equal((await api("/api/preview", {kind: "free", action: excessive})).legal, false);
  const bad = await page.request.post(new URL("/api/free", BASE).href, {data: {action: excessive}});
  assert.equal(bad.ok(), false, "over-stock allocation rejects");
  assert.deepEqual((await readSave(ctx)).game, saved.game, "failed choice is atomic");
  assert.equal((await api("/api/preview", {kind: "free", action: bakeAction(1)})).legal, true);
  assert.deepEqual((await readSave(ctx)).game, saved.game, "preview is read-only");

  await ctx.reload();
  await page.locator("#free").click();
  await page.locator("#freeKind").selectOption("e062-bake");
  const ovenIndex = sources.findIndex(s => s.source.major === "fireplace2");
  await page.locator("#typedBake" + ovenIndex).fill("1");
  await page.locator("#cancel").click();
  assert.deepEqual((await readSave(ctx)).game, saved.game, "optional decline does not consume the offer or stock");
  await page.locator("#free").click();
  await page.locator("#freeKind").selectOption("e062-bake");
  await page.locator("#typedBake" + ovenIndex).fill("1");
  const baked = await ctx.uiPost("/api/free", () => page.locator("#confirm").click());
  assert.equal(baked.ok, true, baked.text);
  view = baked.view;
  assert.equal(view.public.round, round);
  assert.equal(owner(view).supply.grain, stock.grain - 1, "retain the unselected grain");
  assert.equal(owner(view).supply.food, stock.food + 2, "actual Fireplace bread yield");
  assert.equal(view.public.workers_placed[0], before.workers_placed[0], "no person consumed");
  assert.equal(view.public.workers_placed[1], before.workers_placed[1] + 1, "CPU really placed");
  assert.equal(view.public.active_player, 0);
  assert.ok(view.public.workers_placed.every((n, i) => n < view.public.work_quota[i]),
    "all seats still have a person, so the next rejection isolates the once-per-round rule");
  assert.equal(view.free_action_hints?.e062_bake_sources, undefined, "offer consumed");
  const committed = await readSave(ctx);
  const repeated = await page.request.post(new URL("/api/free", BASE).href, {data: {action: bakeAction(1)}});
  assert.equal(repeated.ok(), false, "once per round, even when every player has an unplaced person");
  assert.deepEqual((await readSave(ctx)).game, committed.game);
  await saveReload(ctx, loaded => assert.deepEqual(loaded.public, view.public));
  assert.equal((await readSave(ctx)).game.log.integrity_hash, committed.game.log.integrity_hash);
  const placement = quiet(view);
  assert.ok(placement);
  view = await api("/api/play", {space: placement[0], detail: placement[1]});
  assert.equal(view.public.workers_placed[0], before.workers_placed[0] + 1);
  assert.deepEqual(errors, []);
});


test("E062: actual minor-only Simple Oven allocation and deterministic skip replay", {
  timeout: 300000,
}, async t => {
  const definitions = Object.fromEntries(setupIds.map(id => [id, richOccupation(id)]));
  const ctx = await start(t, {players: 2, cardIds: ["E062", "E064", ...setupIds], definitions});
  const {api, page, errors} = ctx;
  let view = ctx.view;
  const quiet = v => v.legal.includes("meeting_place") ? ["meeting_place", "None"] : idle(v);
  for (const id of setupIds) {
    view = await driveUntil(api, view, v => v.legal.includes("lessons") &&
      v.public.active_player === 0 && !v.decision && !v.harvest && v.hand.includes(id), idle, 700);
    view = await playOccupation(ctx, id);
  }
  view = await driveUntil(api, view, v => v.legal.includes("meeting_place") &&
    v.public.active_player === 0 && !v.decision && !v.harvest && v.hand.includes("E064"), idle, 700);
  const beforeOven = owner(view);
  view = await playMinor(ctx, "E064");
  assert.equal(view.decision?.type, "registered_bake_grant", "the paid ordinary minor oven offers its own on-play action");
  assert.equal(view.decision.source_card, "E064");
  const declined = await ctx.uiPost("/api/decision", () =>
    page.getByRole("button", {name: "辞退する", exact: true}).click());
  assert.equal(declined.ok, true, declined.text);
  view = declined.view;
  assert.ok(owner(view).played_cards.includes("E064"));
  assert.equal(owner(view).supply.clay, beforeOven.supply.clay - 2);
  assert.equal(owner(view).supply.grain, beforeOven.supply.grain);

  view = await driveUntil(api, view, v => v.legal.includes("meeting_place") &&
    v.public.active_player === 0 && !v.decision && !v.harvest && v.hand.includes("E062"), idle, 700);
  view = await playMinor(ctx, "E062");
  assert.ok(owner(view).played_cards.includes("E062"), "the real minor oven meets its printed baking prerequisite");
  const playedRound = view.public.round;
  view = await driveUntil(api, view, v => v.public.round > playedRound &&
    v.public.active_player === 0 && !v.harvest && !v.decision &&
    v.public.workers_placed.every(n => n === 0) && owner(v).supply.grain >= 2, quiet, 700);
  assert.equal(view.public.finished, false);
  assert.deepEqual(owner(view).improvements, [], "no physical major oven can mask the missing minor route");
  const source = {minor: "simple_oven"};
  const sources = view.free_action_hints?.e062_bake_sources;
  assert.deepEqual(sources, [{source, max_grain: 1, food_per_grain: 3}]);
  const before = view.public, stock = owner(view).supply;
  const raw = (await api("/api/save", {})).save_text;
  const action = (source, grain) => ({CardAnytime: {card_id: "E062", effect_index: 0,
    payload: {action_detail: {BakeWithSources: {baking: [{source, grain}]}}}}});
  for (const invalid of [action(source, 2), action({major: "fireplace2"}, 1)]) {
    assert.equal((await api("/api/preview", {kind: "free", action: invalid})).legal, false);
    const rejected = await page.request.post(new URL("/api/free", BASE).href, {data: {action: invalid}});
    assert.equal(rejected.ok(), false, "minor cap and unowned major are rejected");
    assert.equal((await api("/api/save", {})).save_text, raw, "atomic rejection");
  }
  await ctx.reload();
  await page.locator("#free").click();
  await page.locator("#freeKind").selectOption("e062-bake");
  assert.equal(await page.locator("#typedBake0").getAttribute("max"), "1");
  await page.locator("#typedBake0").fill("1");
  await page.locator("#cancel").click();
  assert.equal((await api("/api/save", {})).save_text, raw, "decline leaves the turn untouched");
  await page.locator("#free").click();
  await page.locator("#freeKind").selectOption("e062-bake");
  await page.locator("#typedBake0").fill("1");
  const [sent, baked] = await Promise.all([
    page.waitForRequest(req => req.method() === "POST" && new URL(req.url()).pathname === "/api/free"),
    ctx.uiPost("/api/free", () => page.locator("#confirm").click()),
  ]);
  assert.equal(baked.ok, true, baked.text);
  assert.deepEqual(sent.postDataJSON(), {action: action(source, 1)});
  function check(result) {
    assert.equal(result.public.round, before.round);
    assert.equal(owner(result).supply.grain, stock.grain - 1);
    assert.equal(owner(result).supply.food, stock.food + 3);
    assert.equal(result.public.workers_placed[0], before.workers_placed[0]);
    assert.equal(result.public.workers_placed[1], before.workers_placed[1] + 1);
    assert.equal(result.public.active_player, 0);
    assert.ok(result.public.workers_placed.every((n, i) => n < result.public.work_quota[i]));
    assert.equal(result.free_action_hints?.e062_bake_sources, undefined);
  }
  check(baked.view);
  const committed = (await api("/api/save", {})).save_text;
  const rejectRepeat = await page.request.post(new URL("/api/free", BASE).href,
    {data: {action: action(source, 1)}});
  assert.equal(rejectRepeat.ok(), false);
  assert.equal((await api("/api/save", {})).save_text, committed);
  const {loadSaveText} = require("./support/verify-batch2.cjs");
  assert.deepEqual((await loadSaveText(ctx, committed)).public, baked.view.public);
  assert.equal((await api("/api/save", {})).save_text, committed);

  // Same legitimate opening, deterministic headless Simple allocation. It
  // must no longer fail just because the only oven is a registered minor.
  assert.deepEqual((await loadSaveText(ctx, raw)).public, before);
  const automatic = await api("/api/free", {action: {CardAnytime: {
    card_id: "E062", effect_index: 0, payload: "simple",
  }}});
  check(automatic);
  const autoSave = (await api("/api/save", {})).save_text;
  assert.deepEqual((await loadSaveText(ctx, autoSave)).public, automatic.public);
  assert.equal((await api("/api/save", {})).save_text, autoSave);
  const placement = quiet(automatic);
  assert.ok(placement);
  const next = await api("/api/play", {space: placement[0], detail: placement[1]});
  assert.equal(next.public.workers_placed[0], before.workers_placed[0] + 1);
  assert.deepEqual(errors, []);
});
