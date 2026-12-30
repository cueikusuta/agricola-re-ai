"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, playOccupation, safe, saveReload, setupOccupation, start,
} = require("./support/verify-batch11.cjs");

test("B099: Tutor scores 1 bonus point per own occupation played after it", {
  timeout: 300000,
}, async t => {
  const setupA = setupOccupation("E2E_SETUP_B099_A", {food: 30});
  const setupB = setupOccupation("E2E_SETUP_B099_B", {food: 10});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["B099", "E2E_SETUP_B099_A", "E2E_SETUP_B099_B"],
    definitions: {E2E_SETUP_B099_A: setupA, E2E_SETUP_B099_B: setupB},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B099_A");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, safe);
  view = await playOccupation(ctx, "B099");
  assert.ok(view.public.players[0].played_cards.includes("B099"));
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, safe);
  view = await playOccupation(ctx, "E2E_SETUP_B099_B");
  assert.ok(view.public.players[0].played_cards.includes("E2E_SETUP_B099_B"));

  for (let guard = 0; guard < 400 && !view.public.finished; guard++) {
    if (view.harvest) { view = await finishHarvest(api, view); continue; }
    assert.equal(view.decision, null, `unexpected decision ${view.decision?.type}`);
    const action = safe(view);
    assert.ok(action, `no legal action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
  }
  assert.equal(view.public.finished, true, "the game finishes");
  const score = view.standings.scores.find(entry => entry.player_id === 0);
  assert.equal(score.categories.card_bonus, 1,
    "1 occupation played after Tutor scores 1 bonus point");
  await saveReload(ctx, loaded => {
    assert.equal(loaded.standings.scores.find(entry => entry.player_id === 0).categories.card_bonus, 1);
  });
  assert.deepEqual(errors, []);
});
