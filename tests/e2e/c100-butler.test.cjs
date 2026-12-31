"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, playOccupation, saveReload, setupOccupation, start, quietPick,
} = require("./support/verify-batch17.cjs");

test("C100: Butler scores 4 bonus points when played by round 11 with more rooms than people", {
  timeout: 300000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C100",
    {food: 30, wood: 10, reed: 10, clay: 10, stone: 10});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C100", "E2E_SETUP_C100"],
    definitions: {E2E_SETUP_C100: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C100");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest && v.hand.includes("C100"),
    quietPick, 400);
  view = await playOccupation(ctx, "C100");
  assert.ok(view.public.players[0].played_cards.includes("C100"));
  const playedRound = view.public.round;
  assert.ok(playedRound <= 11, "C100 was played by round 11");

  view = await driveUntil(api, view,
    v => v.legal.includes("farm_expansion") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest &&
      (v.detail_hints?.farm_expansion?.room_cells ?? []).length > 0,
    quietPick, 400);
  const roomCell = view.detail_hints.farm_expansion.room_cells[0];
  view = await api("/api/play", {space: "farm_expansion", detail: {Build: {rooms: [roomCell], stables: []}}});
  const player = view.public.players[0];
  const rooms = player.farm.filter(cell => cell.tile === "Room").length;
  assert.ok(rooms > player.family, "rooms exceed family members");

  let guard = 0;
  while (!view.public.finished && guard++ < 1500) {
    assert.equal(view.decision, null, "no unexpected decision while finishing the game");
    if (view.harvest) { view = await finishHarvest(api, view); continue; }
    const action = quietPick(view);
    assert.ok(action, `no quiet action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
  }
  assert.equal(view.public.finished, true, "the game reached the end");
  assert.equal(view.standings.scores[0].categories.card_bonus, 4,
    "C100 contributes 4 bonus points");

  const scores = JSON.parse(JSON.stringify(view.standings.scores[0]));
  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.finished, true);
    assert.deepEqual(loaded.standings.scores[0], scores);
  });
  assert.deepEqual(errors, []);
});
