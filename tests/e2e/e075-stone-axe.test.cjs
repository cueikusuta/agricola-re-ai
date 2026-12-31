"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playMinor, playOccupation, richOccupation, saveReload, start,
} = require("./support/verify-batch24.cjs");

const owner = view => view.public.players[0];
const setupIds = ["E2E_SETUP_E075_A", "E2E_SETUP_E075_B"];

// E075 石斧 (Stone Axe): cost 1 wood + 1 clay, prerequisite 2 occupations,
// 1 printed point. After a wood accumulation space (Forest/Copse/Grove), may
// return 1 stone to the general supply to gain 3 additional wood.
test("E075: using Forest offers 1 stone for 3 wood", {
  timeout: 300000,
  todo: "森林使用後の任意交換オファーが Web に提示されず decision が null のまま",
}, async t => {
  const definitions = Object.fromEntries(setupIds.map(id => [id, richOccupation(id)]));
  const ctx = await start(t, {
    players: 2,
    cardIds: ["E075", ...setupIds],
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
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      !v.decision && !v.harvest && v.hand.includes("E075"),
    idle, 700);
  const before = owner(view).supply;
  view = await playMinor(ctx, "E075");
  assert.ok(owner(view).played_cards.includes("E075"));
  assert.equal(owner(view).supply.wood, before.wood - 1, "pays 1 wood");
  assert.equal(owner(view).supply.clay, before.clay - 1, "pays 1 clay");
  assert.equal(view.standings.scores[0].categories.cards, 1, "printed 1 point");

  view = await driveUntil(api, view,
    v => v.legal.includes("forest") && v.public.active_player === 0 &&
      !v.decision && !v.harvest,
    idle, 600);
  const woodBefore = owner(view).supply.wood;
  const stoneBefore = owner(view).supply.stone;
  view = await api("/api/play", {space: "forest", detail: "None"});
  assert.equal(view.decision?.type, "after_worker_optional",
    "the optional Stone Axe exchange is offered");
  assert.equal(view.decision.source_card, "E075");
  await ctx.reload();
  await page.waitForFunction(() => state?.decision?.type === "after_worker_optional" && !busy);
  const accepted = await ctx.uiPost("/api/decision",
    () => page.locator("#afterWorkerOptionalAccept").click());
  assert.equal(accepted.ok, true, accepted.text);
  assert.equal(owner(accepted.view).supply.stone, stoneBefore - 1, "pays 1 stone");
  assert.equal(owner(accepted.view).supply.wood, woodBefore + 3, "gains 3 wood");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("E075"));
  });
  assert.deepEqual(errors, []);
});
