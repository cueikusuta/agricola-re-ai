"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, playMinor, playOccupation, saveReload, setupOccupation, start, quietPick,
  emptyCell, fieldCount,
} = require("./support/verify-batch16.cjs");

test("C033: Greening Plan scores 2 bonus points for 4 empty fields at the end", {
  timeout: 360000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C033", {food: 20});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C033", "E2E_SETUP_C033"],
    definitions: {E2E_SETUP_C033: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C033");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quietPick, 400);
  view = await playMinor(ctx, "C033");
  assert.ok(view.public.players[0].played_cards.includes("C033"));

  let guard = 0;
  while (fieldCount(view.public.players[0]) < 4 && !view.public.finished && guard++ < 600) {
    if (view.harvest) { view = await finishHarvest(api, view); continue; }
    if (view.decision) throw new Error(`unexpected decision ${view.decision.type}`);
    if (view.public.active_player === 0 && view.legal.includes("farmland")) {
      view = await api("/api/play", {space: "farmland", detail: {Plow: {cell: emptyCell(view)}}});
      continue;
    }
    const action = quietPick(view);
    assert.ok(action, `no quiet action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: action[1]});
  }
  assert.equal(fieldCount(view.public.players[0]), 4, "four fields were plowed");

  let finish = 0;
  while (!view.public.finished && finish++ < 800) {
    if (view.harvest) { view = await finishHarvest(api, view); continue; }
    assert.equal(view.decision, null);
    const action = quietPick(view);
    assert.ok(action, `no quiet action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: action[1]});
  }
  assert.equal(view.public.finished, true);
  assert.equal(view.standings.scores[0].categories.card_bonus, 2,
    "C033 scores 2 bonus points for 4 empty fields");

  const scores = JSON.parse(JSON.stringify(view.standings.scores[0]));
  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.finished, true);
    assert.deepEqual(loaded.standings.scores[0], scores);
  });
  assert.deepEqual(errors, []);
});
