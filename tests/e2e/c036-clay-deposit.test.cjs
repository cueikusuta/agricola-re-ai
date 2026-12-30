"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playMinor, playOccupation, saveReload, setupOccupation, start,
} = require("./support/verify-batch12.cjs");

function quietPick(v) {
  const space = ["day_laborer", "fishing", "reed_bank", "grain_seeds", "forest"]
    .find(id => v.legal.includes(id));
  return space ? [space, "None"] : null;
}

// Known Web gap: after using Clay Pit, the engine's optional C036 offer is
// not presented by the Web; the play response returns decision null.
test("C036: Clay Deposit offers 1 clay for 1 bonus point after using Clay Pit and returns the clay to the space", {
  timeout: 180000,
  todo: "C036's optional clay-for-bonus-point offer after Clay Pit is not presented by the Web; the play response returns decision null",
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C036", {food: 20});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C036", "E2E_SETUP_C036"],
    definitions: {E2E_SETUP_C036: setup},
  });
  const {api, errors, page} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C036");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quietPick, 400);
  view = await playMinor(ctx, "C036");
  assert.ok(view.public.players[0].played_cards.includes("C036"));

  view = await driveUntil(api, view,
    v => v.legal.includes("clay_pit") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quietPick, 400);
  const clayBefore = view.public.players[0].supply.clay;
  const pointsBefore = view.public.players[0].bonus_points ?? 0;
  view = await api("/api/play", {space: "clay_pit", detail: "None"});
  assert.ok(view.decision, "C036 must present the optional clay-for-bonus-point exchange");
  assert.equal(view.decision.type, "after_worker_optional");
  assert.equal(view.decision.source_card, "C036");

  await ctx.reload();
  const accepted = await ctx.uiPost("/api/decision", () => page.locator("#afterWorkerOptionalAccept").click());
  assert.equal(accepted.ok, true, accepted.text);
  view = accepted.view;
  assert.equal((view.public.players[0].bonus_points ?? 0), pointsBefore + 1,
    "C036 grants 1 bonus point after paying 1 clay");
  assert.equal(view.public.players[0].supply.clay, clayBefore,
    "the paid clay went back to the Clay Pit accumulation space");
  const accumulated = view.public.accumulations?.clay_pit ?? view.public.accumulation?.clay_pit ?? null;
  if (accumulated !== null) {
    assert.ok(accumulated >= 1, "the Clay Pit accumulation holds the returned clay");
  }

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("C036"));
    assert.equal(loaded.public.players[0].bonus_points ?? 0, view.public.players[0].bonus_points ?? 0);
  });
  assert.deepEqual(errors, []);
});
