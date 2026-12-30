"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {drive, finishHarvestApi, idleAction, playMinor, playOccupation, saveReload, start} = require("./support/verify-batch2.cjs");

test("A022: Telegram marks the round ten-plus fences ahead and grants an extra person there", {
  timeout: 180000,
}, async t => {
  const setup = {
    id: "E2E_SETUP_A022", kind: "occupation", cost: [], points: 0,
    effects: [
      {OnPlayGain: {good: "wood", amount: 12}},
      {OnPlayGain: {good: "reed", amount: 4}},
      {OnPlayGain: {good: "clay", amount: 8}},
      {OnPlayGain: {good: "stone", amount: 4}},
      {OnPlayGain: {good: "food", amount: 8}},
    ],
  };
  const ctx = await start(t, {cardIds: ["A022", "E2E_SETUP_A022"], definitions: {E2E_SETUP_A022: setup}});
  const {errors, api, reload} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A022");
  view = await drive(api, view,
    v => v.legal.includes("fencing") && !v.decision,
    v => v.legal.includes("forest") ? ["forest", "None"] : idleAction(v));
  view = await api("/api/play", {space: "fencing", detail: {Fence: {pastures: [[12, 13]]}}});
  assert.equal(view.public.players[0].fences.length, 6);
  view = await drive(api, view, v => v.legal.includes("meeting_place") && !v.decision, v => idleAction(v));
  await reload();
  const before = view.public.players[0];
  view = await playMinor(ctx, "A022");
  const after = view.public.players[0];
  assert.equal(after.supply.food, before.supply.food - 2, "2 food cost");
  assert.equal(after.played_cards.includes("A022"), true);
  const target = after.card_play_rounds["A022"] + (15 - after.fences.length);
  assert.ok(target <= 14, `target round ${target} fits the game`);
  const deliveries = after.round_space_deliveries ?? {};
  assert.deepEqual(deliveries[String(target)]?.[0]?.payload, "marker");
  assert.equal(deliveries[String(target)][0].card_id, "A022");

  let guard = 0;
  while (view.public.round < target && guard++ < 200) {
    if (view.harvest) { view = await finishHarvestApi(api, view); continue; }
    const action = idleAction(view);
    assert.ok(action, `no idle action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
  }
  assert.equal(view.public.round, target);
  assert.equal(view.public.work_quota[0], view.public.players[0].family + 1,
    "one extra person is available only in the marked round");
  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.round, target);
    assert.equal(loaded.public.work_quota[0], view.public.work_quota[0]);
  });
  assert.deepEqual(errors, []);
});
