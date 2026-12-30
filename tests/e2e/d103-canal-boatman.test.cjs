"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, filler, playOccupation, richSetup, start,
} = require("./support/verify-batch20.cjs");

test("D103: Canal Boatman offers the optional 1-food person-on-card reward after Fishing", {
  timeout: 300000,
  todo: "漁または葦原使用後の任意1食料で人物を置く D103 offer が Web に提示されない（after_worker_optional の許可リスト外）",
}, async t => {
  const setup = richSetup("E2E_SETUP_D103");
  const ctx = await start(t, {
    players: 2,
    cardIds: ["D103", "E2E_SETUP_D103"],
    definitions: {E2E_SETUP_D103: setup},
  });
  const {api, errors} = ctx;
  const choose = filler(["lessons", "meeting_place", "fishing", "reed_bank"]);
  let view = await playOccupation(ctx, "E2E_SETUP_D103");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.round >= 2 && v.hand.includes("D103") && !v.decision && !v.harvest,
    choose, 600);
  view = await playOccupation(ctx, "D103");
  assert.ok(view.public.players[0].played_cards.includes("D103"));
  view = await driveUntil(api, view,
    v => v.legal.includes("fishing") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && !v.harvest,
    choose, 600);
  const before = view.public.players[0];
  view = await api("/api/play", {space: "fishing", detail: "None"});
  assert.equal(view.decision?.source_card, "D103",
    "the optional 1-food Canal Boatman offer is presented after Fishing");
  assert.deepEqual(errors, []);
});
