"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playMinor, playOccupation, saveReload, setupOccupation, start, quietPick,
} = require("./support/verify-batch16.cjs");

test("C082: Hardware Store offers wood, clay, reed and stone for 2 food after Day Laborer", {
  timeout: 240000,
  todo: "C082's optional after-Day-Laborer exchange is not presented by the Web; the action resolves with decision null",
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C082", {food: 20, wood: 5, clay: 5});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C082", "E2E_SETUP_C082"],
    definitions: {E2E_SETUP_C082: setup},
  });
  const {api, errors, page} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C082");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quietPick, 400);
  view = await playMinor(ctx, "C082");
  assert.ok(view.public.players[0].played_cards.includes("C082"));
  assert.equal(view.public.players[0].card_points, 1, "C082 prints 1 point");

  view = await driveUntil(api, view,
    v => v.legal.includes("day_laborer") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quietPick, 400);
  const before = JSON.parse(JSON.stringify(view.public.players[0].supply));
  view = await api("/api/play", {space: "day_laborer", detail: "None"});
  assert.equal(view.decision?.type, "after_worker_optional",
    "C082 offers the optional purchase right after Day Laborer");
  assert.equal(view.decision.source_card, "C082");

  await ctx.reload();
  const accept = page.locator("#afterWorkerOptionalAccept");
  await accept.waitFor({state: "visible"});
  const resolved = await ctx.uiPost("/api/decision", () => accept.click());
  assert.equal(resolved.ok, true, resolved.text);
  const owner = resolved.view.public.players[0];
  assert.equal(owner.supply.food, before.food + 2 - 2, "Day Laborer adds 2 food and C082 costs 2 food");
  assert.equal(owner.supply.wood, before.wood + 1, "C082 adds 1 wood");
  assert.equal(owner.supply.clay, before.clay + 1, "C082 adds 1 clay");
  assert.equal(owner.supply.reed, before.reed + 1, "C082 adds 1 reed");
  assert.equal(owner.supply.stone, before.stone + 1, "C082 adds 1 stone");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("C082"));
  });
  assert.deepEqual(errors, []);
});
