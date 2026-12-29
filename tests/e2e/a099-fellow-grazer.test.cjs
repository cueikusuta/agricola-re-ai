"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation} = require("./support/verify.cjs");
const {drive, finishHarvestApi, idleAction, playOccupation, saveReload, start} = require("./support/verify-batch2.cjs");

test("A099: Fellow Grazer scores 2 bonus points for a pasture covering at least 3 spaces", {
  timeout: 240000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A099", {wood: 18, food: 10});
  const ctx = await start(t, {cardIds: ["A099", "E2E_SETUP_A099"], definitions: {E2E_SETUP_A099: setup}});
  const {errors, api, reload} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A099");
  view = await drive(api, view, v => v.legal.includes("lessons") && !v.decision, v => idleAction(v));
  await reload();
  view = await playOccupation(ctx, "A099");
  assert.ok(view.public.players[0].played_cards.includes("A099"));

  view = await drive(api, view, v => v.legal.includes("fencing") && !v.decision, v => idleAction(v));
  const cells = view.public.players[0].farm.map((c, i) => c.tile === "Empty" ? i : -1).filter(i => i >= 0).slice(0, 3);
  assert.equal(cells.length, 3);
  view = await api("/api/play", {space: "fencing", detail: {Fence: {pastures: [cells]}}});
  assert.equal(view.public.players[0].pastures[0].cells.length, 3, "a 3-space pasture was built");

  for (let guard = 0; guard < 400 && !view.public.finished; guard++) {
    if (view.harvest) { view = await finishHarvestApi(api, view); continue; }
    assert.equal(view.decision, null, `unexpected decision ${view.decision?.type}`);
    const action = idleAction(view);
    assert.ok(action, `no legal action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
  }
  assert.equal(view.public.finished, true, "the game finishes");
  const score = view.standings.scores.find(s => s.player_id === 0);
  assert.equal(score.categories.card_bonus, 2, "a 3-space pasture scores 2 bonus points");
  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.finished, true);
    assert.equal(loaded.standings.scores.find(s => s.player_id === 0).categories.card_bonus, 2);
  });
  assert.deepEqual(errors, []);
});
