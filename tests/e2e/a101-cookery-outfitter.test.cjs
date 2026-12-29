"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation} = require("./support/verify.cjs");
const {drive, finishHarvestApi, idleAction, playOccupation, saveReload, start} = require("./support/verify-batch2.cjs");

test("A101: Cookery Outfitter scores 1 bonus point per cooking improvement", {
  timeout: 240000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A101", {clay: 4, food: 12});
  const ctx = await start(t, {cardIds: ["A101", "E2E_SETUP_A101"], definitions: {E2E_SETUP_A101: setup}});
  const {errors, api, reload} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A101");
  view = await drive(api, view, v => v.legal.includes("lessons") && !v.decision, v => idleAction(v));
  await reload();
  view = await playOccupation(ctx, "A101");
  assert.ok(view.public.players[0].played_cards.includes("A101"));

  view = await drive(api, view, v => v.legal.includes("major_improvement") && !v.decision, v => idleAction(v));
  view = await api("/api/play", {space: "major_improvement", detail: {Buy: {improvement: "fireplace2", instant_bake: 0}}});
  assert.ok(view.public.players[0].improvements.includes("fireplace2"), "a cooking improvement is owned");

  for (let guard = 0; guard < 400 && !view.public.finished; guard++) {
    if (view.harvest) { view = await finishHarvestApi(api, view); continue; }
    assert.equal(view.decision, null, `unexpected decision ${view.decision?.type}`);
    const action = idleAction(view);
    assert.ok(action, `no legal action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
  }
  assert.equal(view.public.finished, true, "the game finishes");
  const score = view.standings.scores.find(s => s.player_id === 0);
  assert.equal(score.categories.card_bonus, 1, "one cooking improvement scores 1 bonus point");
  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.finished, true);
    assert.equal(loaded.standings.scores.find(s => s.player_id === 0).categories.card_bonus, 1);
  });
  assert.deepEqual(errors, []);
});
