"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playMinor, playOccupation, richOccupation, saveReload, start,
} = require("./support/verify-batch24.cjs");

const owner = view => view.public.players[0];
const setupIds = ["E2E_SETUP_E062_A", "E2E_SETUP_E062_B", "E2E_SETUP_E062_C"];

// E062 発酵生地 (Sour Dough): free minor improvement, prerequisite 3 occupations
// and 1 baking improvement, 1 printed point. Once per round, if every player
// still has an unplaced person, may skip placing a person and take a Bake Bread
// action instead.
test("E062: with the prerequisites the Web offers the skip-placement bake action", {
  timeout: 300000,
  todo: "Web に E062 の「人物配置をスキップしてパンを焼く」anytime 操作の提示がなく、使えない",
}, async t => {
  const definitions = Object.fromEntries(setupIds.map(id => [id, richOccupation(id)]));
  const ctx = await start(t, {
    players: 2,
    cardIds: ["E062", ...setupIds],
    definitions,
  });
  const {api, page, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && v.hand.includes(setupIds[0]),
    idle, 400);
  for (const id of setupIds) {
    view = await driveUntil(api, view,
      v => v.legal.includes("lessons") && v.public.active_player === 0 &&
        !v.decision && !v.harvest && v.hand.includes(id),
      idle, 700);
    view = await playOccupation(ctx, id);
  }
  view = await driveUntil(api, view,
    v => v.legal.includes("major_improvement") && v.public.active_player === 0 &&
      !v.decision && !v.harvest &&
      v.public.workers_placed[0] < v.public.work_quota[0],
    idle, 700);
  await ctx.reload();
  await ctx.openSpace("major_improvement");
  await page.locator("#buyKind").selectOption("major");
  await page.locator("#buy").selectOption("fireplace2");
  const bought = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(bought.ok, true, bought.text);
  view = bought.view;

  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      !v.decision && !v.harvest && v.hand.includes("E062"),
    idle, 700);
  view = await playMinor(ctx, "E062");
  assert.ok(owner(view).played_cards.includes("E062"));
  assert.equal(view.standings.scores[0].categories.cards, 1, "printed 1 point");

  const allHaveUnplaced = view.public.players.every((_, index) =>
    view.public.workers_placed[index] < view.public.work_quota[index]);
  assert.ok(allHaveUnplaced, "every player still has an unplaced person");
  assert.ok(view.free_action_hints?.exchanges?.some(item => item.CardAnytime?.card_id === "E062"),
    "the Web offers the Sour Dough skip-and-bake action");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("E062"));
  });
  assert.deepEqual(errors, []);
});
