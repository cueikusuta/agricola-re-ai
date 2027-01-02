"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  RENOVATE, driveQuiet, openHand, playOccupation, richOccupation, start,
} = require("./support/verify-batch25.cjs");

// E126 収税官 (Tax Collector): once in a stone house, at the start of each
// round choose one of 2 wood, 2 clay, 1 reed, or 1 stone.
test("E126: a stone house offers the four-way round-start resource choice", {
  timeout: 300000,
  todo: "E126の石の家ラウンド開始時、4択の選択UIが提示されず木2が自動取得される(engineは先頭の選択肢を固定取得)",
}, async t => {
  const ctx = await start(t, {
    players: 2,
    cardIds: ["E126", "E2E_SETUP_E126"],
    definitions: {E2E_SETUP_E126: richOccupation("E2E_SETUP_E126")},
  });
  const {api, errors} = ctx;
  let view = await openHand(ctx, "E2E_SETUP_E126", "E126");
  view = await playOccupation(ctx, "E126");
  assert.ok(view.public.players[0].played_cards.includes("E126"));
  for (const house of ["clay", "stone"]) {
    view = await driveQuiet(api, view,
      v => v.legal.includes("house_redevelopment") && v.public.active_player === 0 &&
        v.public.workers_placed[0] < v.public.work_quota[0]);
    view = await api("/api/play", {space: "house_redevelopment", detail: RENOVATE});
    assert.equal(view.public.players[0].house, house);
  }
  const round = view.public.round;
  view = await driveQuiet(api, view, v => v.public.round > round);
  assert.ok(view.decision && view.decision.source_card === "E126" && view.decision.options?.length === 4,
    "the round start offers the E126 choice of 2 wood, 2 clay, 1 reed, or 1 stone");
  assert.deepEqual(errors, []);
});
