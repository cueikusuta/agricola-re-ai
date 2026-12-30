"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  animalCount, driveUntil, idle, playOccupation, saveReload, start,
} = require("./support/verify-batch17.cjs");

test("C166: Cattle Whisperer schedules one cattle on round +5 and round +8", {
  timeout: 300000,
}, async t => {
  const ctx = await start(t, {players: 4, cardIds: ["C166"]});
  const {api, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && v.hand.includes("C166") && !v.decision,
    idle, 300);
  view = await playOccupation(ctx, "C166");
  const playedRound = view.public.players[0].card_play_rounds["C166"];
  assert.ok(playedRound >= 1);
  const deliveries = view.public.players[0].round_space_deliveries;
  const rounds = Object.keys(deliveries).map(Number).sort((a, b) => a - b);
  assert.deepEqual(rounds, [playedRound + 5, playedRound + 8].filter(r => r <= 14),
    "cattle are scheduled on the printed future rounds");
  const target = rounds[0];
  const before = animalCount(view.public.players[0], "cattle");
  view = await driveUntil(api, view, v => v.public.round >= target, idle, 600);
  assert.equal(animalCount(view.public.players[0], "cattle"), before + 1,
    "the scheduled cattle is received at the round start");
  assert.equal(view.public.players[0].round_space_deliveries[String(target)], undefined,
    "the received round marker is cleared");
  await saveReload(ctx, loaded => {
    assert.equal(animalCount(loaded.public.players[0], "cattle"), before + 1);
  });
  assert.deepEqual(errors, []);
});
