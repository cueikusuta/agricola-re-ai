"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation} = require("./support/verify.cjs");
const {drive, finishHarvestApi, idleAction, playOccupation, saveReload, start} = require("./support/verify-batch2.cjs");

test("A098: Stable Architect scores 1 bonus point per unfenced stable at the end of the game", {
  timeout: 240000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A098", {wood: 10, reed: 4, food: 10});
  const ctx = await start(t, {cardIds: ["A098", "E2E_SETUP_A098"], definitions: {E2E_SETUP_A098: setup}});
  const {errors, api, reload} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A098");
  view = await drive(api, view, v => v.legal.includes("lessons") && !v.decision, v => idleAction(v));
  await reload();
  view = await playOccupation(ctx, "A098");
  assert.ok(view.public.players[0].played_cards.includes("A098"));

  view = await drive(api, view, v => v.legal.includes("farm_expansion") && !v.decision, v => idleAction(v));
  const cell = view.public.players[0].farm.findIndex(c => c.tile === "Empty");
  view = await api("/api/play", {space: "farm_expansion", detail: {Build: {rooms: [], stables: [cell]}}});
  assert.equal(view.public.players[0].farm[cell].stable, true, "one unfenced stable stands on the farm");

  for (let guard = 0; guard < 400 && !view.public.finished; guard++) {
    if (view.harvest) { view = await finishHarvestApi(api, view); continue; }
    assert.equal(view.decision, null, `unexpected decision ${view.decision?.type}`);
    const action = idleAction(view);
    assert.ok(action, `no legal action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
  }
  assert.equal(view.public.finished, true, "the game finishes");
  const score = view.standings.scores.find(s => s.player_id === 0);
  assert.equal(score.categories.card_bonus, 1, "1 unfenced stable scores 1 bonus point");
  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.finished, true);
    assert.equal(loaded.standings.scores.find(s => s.player_id === 0).categories.card_bonus, 1);
  });
  assert.deepEqual(errors, []);
});
