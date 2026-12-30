"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playOccupation, readSave, richOccupation, saveReload, start,
} = require("./support/verify-batch23.cjs");

// D101 菓子職人 (Sugar Baker): occupation, free, 0 points. Each time the
// owner uses Grain Utilization, may pay 1 food (placed on that space for the
// next visitor) to buy 1 bonus point.
test("D101: Grain Utilization offers 1 food for 1 bonus point", {
  timeout: 300000,
  todo: "穀物活用使用後の任意1食料→1ボーナス点オファー（after_worker_optional）がWebに提示されず decision が null のまま",
}, async t => {
  const setup = richOccupation("E2E_SETUP_D101", [
    {OnPlayPlowField: {fields: 1, adjacent: false, vegetable_only: false}},
  ]);
  const ctx = await start(t, {
    players: 2,
    cardIds: ["D101", "E2E_SETUP_D101"],
    definitions: {E2E_SETUP_D101: setup},
  });
  const {api, page, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && v.hand.includes("E2E_SETUP_D101"),
    idle, 400);
  view = await playOccupation(ctx, "E2E_SETUP_D101");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      !v.decision && !v.harvest && v.hand.includes("D101"),
    idle, 600);
  view = await playOccupation(ctx, "D101");
  assert.ok(view.public.players[0].played_cards.includes("D101"));

  view = await driveUntil(api, view,
    v => v.legal.includes("grain_utilization") && v.public.active_player === 0 &&
      !v.decision && !v.harvest && v.public.workers_placed[0] < v.public.work_quota[0],
    idle, 600);
  const field = view.public.players[0].farm
    .map((cell, index) => (cell.tile && typeof cell.tile === "object" && cell.tile.Field ? index : -1))
    .find(index => index >= 0);
  assert.ok(field >= 0, "the setup plowed a field");
  const foodBefore = view.public.players[0].supply.food;
  const bonusBefore = view.standings.scores[0].categories.bonus_points;
  view = await api("/api/play", {
    space: "grain_utilization",
    detail: {Sow: {plantings: [{cell: field, crop: "grain", extra: false}], bake: 0}},
  });
  assert.equal(view.decision?.type, "after_worker_optional",
    "the optional Sugar Baker purchase is offered");
  assert.equal(view.decision.source_card, "D101");
  await page.reload();
  await page.waitForFunction(() => state?.decision?.type === "after_worker_optional" && !busy);
  const resolved = await ctx.uiPost("/api/decision",
    () => page.locator("#afterWorkerOptionalAccept").click());
  assert.equal(resolved.ok, true, resolved.text);
  const after = resolved.view.public.players[0];
  assert.equal(after.supply.food, foodBefore - 1, "pays 1 food");
  assert.equal(resolved.view.standings.scores[0].categories.bonus_points, bonusBefore + 1,
    "buys 1 bonus point");
  const save = await readSave(ctx);
  assert.equal(save.game.public.card_accumulations?.["0"]?.["D101"]?.food ?? 0, 0,
    "the card itself holds no token");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("D101"));
    assert.equal(loaded.public.players[0].supply.food, after.supply.food);
  });
  assert.deepEqual(errors, []);
});
