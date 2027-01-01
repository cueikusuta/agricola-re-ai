"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveQuiet, neighborHand, playMinor, playOccupation, pick, saveReload, setupOccupation, start,
} = require("./support/verify-batch14.cjs");

test("C003: Carriage Trip offers an extra placement and passes to the left neighbor", {
  timeout: 300000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C003", {food: 20, wood: 6, reed: 3, clay: 3});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C003", "E2E_SETUP_C003"],
    definitions: {E2E_SETUP_C003: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C003");
  view = await driveQuiet(ctx, view,
    v => v.public.round >= 2 && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && v.legal.includes("meeting_place") &&
      !v.decision && !v.harvest);
  view = await playMinor(ctx, "C003");
  assert.equal(view.decision?.type, "c003_extra_placement", "C003 offers the extra placement");
  assert.equal(view.decision?.source_card, "C003");
  assert.notEqual(await neighborHand(ctx), undefined);

  view = await api("/api/decision", {
    decision_id: view.decision.decision_id,
    confirmed: true,
  });
  assert.equal(view.decision ?? null, null, "the C003 offer is consumed");
  assert.equal(view.public.active_player, 0, "the owner keeps the turn for the extra placement");
  assert.equal(view.public.workers_placed[0], 1, "only the original placement used a person");
  assert.equal(view.public.players[0].played_cards.includes("C003"), false,
    "C003 does not stay in the owner's played area");
  assert.ok((await neighborHand(ctx)).includes("C003"),
    "C003 passes to the left neighbor's hand");

  const action = pick(view);
  assert.ok(action, "the owner has a filler placement for the extra person");
  const roundBefore = view.public.round;
  const supplyBefore = JSON.stringify(view.public.players[0].supply);
  view = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
  assert.ok(view.public.round > roundBefore ||
    JSON.stringify(view.public.players[0].supply) !== supplyBefore,
  "the extra placement was carried out");
  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.players[0].played_cards.includes("C003"), false);
  });
  assert.ok((await neighborHand(ctx)).includes("C003"));
  assert.deepEqual(errors, []);
});
