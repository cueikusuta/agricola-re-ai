"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation} = require("./support/verify.cjs");
const {drive, idleAction, playOccupation, start} = require("./support/verify-batch2.cjs");

test("A111: Wall Builder offers the optional food placement on the next 4 round spaces after building a room", {
  timeout: 180000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A111", {wood: 10, reed: 4, food: 10});
  const ctx = await start(t, {cardIds: ["A111", "E2E_SETUP_A111"], definitions: {E2E_SETUP_A111: setup}});
  const {api} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A111");
  view = await drive(api, view, v => v.legal.includes("lessons") && !v.decision, v => idleAction(v));
  view = await playOccupation(ctx, "A111");
  view = await drive(api, view, v => v.legal.includes("farm_expansion") && !v.decision, v => idleAction(v));
  const cell = view.public.players[0].farm.findIndex(c => c.tile === "Empty");
  view = await api("/api/play", {space: "farm_expansion", detail: {Build: {rooms: [cell], stables: []}}});
  assert.ok(view.decision && view.decision.type === "a111_round_food",
    "A111's optional room-construction reward must present a decision");
  view = await api("/api/decision", {decision_id: view.decision.decision_id, a111_place_food: false});
  assert.equal(Object.keys(view.public.players[0].round_space_deliveries || {}).length, 0,
    "declining A111 schedules no food on round spaces");
  view = await drive(api, view, v => v.legal.includes("farm_expansion") && !v.decision, v => idleAction(v));
  const cell2 = view.public.players[0].farm.findIndex(c => c.tile === "Empty");
  assert.ok(cell2 >= 0, "a second room site must be available");
  view = await api("/api/play", {space: "farm_expansion", detail: {Build: {rooms: [cell2], stables: []}}});
  assert.ok(view.decision && view.decision.type === "a111_round_food",
    "A111 triggers again after the next room-building event");
  view = await api("/api/decision", {decision_id: view.decision.decision_id, a111_place_food: true});
  const scheduled = Object.keys(view.public.players[0].round_space_deliveries || {});
  assert.equal(scheduled.length, 4, "accepting A111 places food on the next 4 round spaces");
});
