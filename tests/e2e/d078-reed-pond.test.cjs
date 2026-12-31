"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, filler, playMinor, playOccupation, plainOccupation, richSetup, saveReload, start,
} = require("./support/verify-batch20.cjs");

test("D078: Reed Pond schedules 1 reed on each of the next 3 round starts", {
  timeout: 360000,}, async t => {
  const setup = richSetup("E2E_SETUP_D078");
  const definitions = {
    E2E_SETUP_D078: setup,
    O1: plainOccupation("O1"),
    O2: plainOccupation("O2"),
  };
  const ctx = await start(t, {
    players: 2,
    cardIds: ["D078", "E2E_SETUP_D078", "O1", "O2"],
    definitions,
  });
  const {api, errors} = ctx;
  const choose = filler(["lessons", "meeting_place", "reed_bank", "resource_market"]);
  let view = ctx.view;
  let occupationRound = 0;
  for (const id of ["E2E_SETUP_D078", "O1", "O2"]) {
    view = await driveUntil(api, view,
      v => v.legal.includes("lessons") && v.public.active_player === 0 &&
        v.hand.includes(id) && !v.decision && !v.harvest,
      choose, 700);
    occupationRound = view.public.round;
    view = await playOccupation(ctx, id, "lessons");
  }
  view = await driveUntil(api, view,
    v => v.public.round > occupationRound && v.legal.includes("meeting_place") &&
      v.public.active_player === 0 && v.hand.includes("D078") &&
      !v.decision && !v.harvest,
    choose, 700);
  view = await playMinor(ctx, "D078");
  const owner = view.public.players[0];
  assert.ok(owner.played_cards.includes("D078"));
  const playedRound = view.public.round;
  const schedule = owner.round_space_deliveries ?? {};
  for (const target of [playedRound + 1, playedRound + 2, playedRound + 3].filter(r => r <= 14)) {
    const entries = schedule[String(target)] ?? [];
    assert.ok(entries.some(entry => entry.card_id === "D078"),
      `D078 delivers a reed on round ${target} (played round ${playedRound}, schedule ${JSON.stringify(schedule)})`);
  }
  const reedBefore = owner.supply.reed;
  view = await driveUntil(api, view, v => v.public.round > playedRound, choose, 500);
  assert.equal(view.public.players[0].supply.reed, reedBefore + 1,
    "the owner gains 1 reed at the start of the next round");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("D078"));
    assert.equal(loaded.public.players[0].supply.reed, reedBefore + 1);
  });
  assert.deepEqual(errors, []);
});
