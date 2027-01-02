"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation} = require("./support/verify.cjs");
const {drive, finishHarvestApi, idleAction, playOccupation, saveReload, start} = require("./support/verify-batch2.cjs");

test("A127: Lodger houses one extra person until the round-9 returning-home phase", {
  timeout: 240000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A127", {food: 24});
  const ctx = await start(t, {
    players: 3,
    cardIds: ["A127", "E2E_SETUP_A127"],
    definitions: {E2E_SETUP_A127: setup},
  });
  const {errors, api, reload} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A127");
  view = await drive(api, view, v => v.legal.includes("lessons") && !v.decision, v => idleAction(v));
  await reload();
  view = await playOccupation(ctx, "A127");
  assert.ok(view.public.players[0].played_cards.includes("A127"));
  assert.equal(view.public.players[0].family, 2);

  view = await drive(api, view, v => v.legal.includes("family_growth_with_room") && !v.decision, v => idleAction(v));
  view = await api("/api/play", {space: "family_growth_with_room", detail: "None"});
  assert.equal(view.public.players[0].family, 3,
    "the Lodger's extra housing allows a third family member in the two-room house");

  for (let guard = 0; guard < 240 && view.public.round <= 9 && !view.public.finished; guard++) {
    if (view.harvest) { view = await finishHarvestApi(api, view); continue; }
    assert.equal(view.decision, null, `unexpected decision ${view.decision?.type}`);
    const action = idleAction(view);
    assert.ok(action, `no legal action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
  }
  assert.ok(view.public.round > 9, "the game reached round 10");
  assert.equal(view.public.players[0].family, 2,
    "the third person is removed when the Lodger expires at round 9 without another room");
  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.players[0].family, 2);
    assert.ok(loaded.public.players[0].played_cards.includes("A127"));
  });
  assert.deepEqual(errors, []);
});
