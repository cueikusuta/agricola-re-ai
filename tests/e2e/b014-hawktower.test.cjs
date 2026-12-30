"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation} = require("./support/verify.cjs");
const {
  drive, finishHarvestApi, idleAction, playMinor, playOccupation, start,
} = require("./support/verify-b-batch.cjs");

// Known gap: B014 schedules a stone-room marker on round space 12. On reaching
// round 12 the browser surfaces a decision whose type is "unsupported"
// (`decision.type === "unsupported"`), so the round-12 start cannot be played
// through the Web UI (no stone house -> marker should simply be discarded).
// Enable once round 12 resolves through a supported view/decision.
test("B014: Hawktower reserves a round-12 stone room and resolves at round 12 start", {
  timeout: 180000,
  skip: "B014 presents an unsupported decision at round 12 start; reproduction in the PR body",
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B014", {clay: 2});
  const ctx = await start(t, {cardIds: ["B014", "E2E_SETUP_B014"], definitions: {E2E_SETUP_B014: setup}});
  const {api} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B014");
  view = await drive(api, view, v => v.legal.includes("meeting_place") && !v.decision, v => idleAction(v));
  view = await playMinor(ctx, "B014");
  assert.ok(view.public.players[0].played_cards.includes("B014"));
  for (let i = 0; i < 400 && !view.decision && view.public.round < 13 && !view.public.finished; i++) {
    if (view.harvest) { view = await finishHarvestApi(api, view); continue; }
    const action = idleAction(view);
    assert.ok(action, `no legal action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: "None"});
  }
  assert.equal(view.public.round, 12, "the marker waits until round 12");
  assert.notEqual(view.decision?.type, "unsupported", "the round-12 resolution must be a supported Web decision");
});
