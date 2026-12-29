"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {drive, idleAction, playMinor, playOccupation, start} = require("./support/verify-batch2.cjs");

// Known gap: with A018 played, the start player's first Farmland/Cultivation
// action plows the 2 extra fields immediately (card_uses_game A018=1) with no
// optional accept/decline decision in the Web response, although the spec
// marks after_worker_space.plow_field optional: true. Enable this test once
// the optional choice is wired.
test("A018: first-person Farmland offers the optional extra 2-field plow", {
  timeout: 150000,
  skip: "A018 auto-plows 2 extra fields with no optional decision; reproduction in the PR body",
}, async t => {
  const setup1 = {
    id: "E2E_SETUP_A018_1", kind: "occupation", cost: [], points: 0,
    effects: [
      {OnPlayGain: {good: "wood", amount: 4}},
      {OnPlayGain: {good: "clay", amount: 4}},
      {OnPlayGain: {good: "reed", amount: 4}},
      {OnPlayGain: {good: "stone", amount: 4}},
      {OnPlayGain: {good: "food", amount: 6}},
    ],
  };
  const setup2 = {id: "E2E_SETUP_A018_2", kind: "occupation", cost: [], points: 0, effects: []};
  const ctx = await start(t, {
    cardIds: ["A018", "E2E_SETUP_A018_1", "E2E_SETUP_A018_2"],
    definitions: {E2E_SETUP_A018_1: setup1, E2E_SETUP_A018_2: setup2},
  });
  const {api} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A018_1");
  view = await drive(api, view, v => v.legal.includes("lessons") && !v.decision, v => idleAction(v));
  view = await playOccupation(ctx, "E2E_SETUP_A018_2");
  view = await drive(api, view, v => v.legal.includes("meeting_place") && !v.decision, v => idleAction(v));
  view = await playMinor(ctx, "A018");
  view = await drive(api, view,
    v => v.public.start_player === 0 && v.legal.includes("farmland") && !v.decision,
    v => idleAction(v));
  const cell = view.public.players[0].farm.findIndex(c => c.tile === "Empty");
  const acted = await api("/api/play", {space: "farmland", detail: {Plow: {cell}}});
  assert.ok(acted.decision, "A018 must offer the optional extra-field plow decision");
  assert.equal(acted.decision.type, "plow_fields");
});
