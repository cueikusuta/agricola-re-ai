"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, idle, playOccupation, richSetup, saveReload, start,
} = require("./support/verify-batch21.cjs");

const owner = view => view.public.players[0];
const roomCount = player => player.farm.filter(cell => cell.tile === "Room").length;

// D087 建築士 (Master Builder): once the owner has 5 rooms, may once per game
// build 1 room of the current house material for free (anytime).
test("D087: with 5 rooms the browser offers the once-per-game free room", {
  timeout: 400000,
}, async t => {
  const setup = richSetup("E2E_SETUP_D087", {wood: 30});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["D087", "E2E_SETUP_D087"],
    definitions: {E2E_SETUP_D087: setup},
  });
  const {api, page, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && v.hand.includes("E2E_SETUP_D087"),
    idle, 400);
  view = await playOccupation(ctx, "E2E_SETUP_D087");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.hand.includes("D087") && !v.decision && !v.harvest,
    idle, 600);
  view = await playOccupation(ctx, "D087");
  assert.ok(owner(view).played_cards.includes("D087"));

  for (let step = 0; step < 900 && !view.public.finished; step++) {
    if (view.decision) throw new Error(`unexpected decision ${view.decision.type}`);
    if (view.harvest) { view = await finishHarvest(api, view); continue; }
    if (roomCount(owner(view)) >= 5) break;
    if (view.legal.includes("farm_expansion") &&
      (view.detail_hints?.farm_expansion?.room_cells ?? []).length > 0) {
      const cell = view.detail_hints.farm_expansion.room_cells[0];
      view = await api("/api/play", {
        space: "farm_expansion",
        detail: {Build: {rooms: [cell], stables: []}},
      });
      continue;
    }
    const action = idle(view);
    assert.ok(action, `no filler action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: "None"});
  }
  assert.equal(roomCount(owner(view)), 5, "five rooms satisfy the D087 gate");
  const woodBefore = owner(view).supply.wood;
  await page.reload();
  await page.waitForFunction(() => !!state && !busy);
  const hints = await page.evaluate(() => state.free_action_hints);
  const index = (hints?.exchanges ?? []).findIndex(item => item.CardAnytime?.card_id === "D087");
  assert.ok(index >= 0, "the browser lists D087's free room anytime action");
  await page.locator("#free").click();
  await page.locator("#freeKind").selectOption(`exchange:${index}`);
  const accepted = await ctx.uiPost("/api/free", () => page.locator("#confirm").click());
  assert.equal(accepted.ok, true, accepted.text);
  assert.equal(roomCount(owner(accepted.view)), 6, "one free room is added");
  assert.equal(owner(accepted.view).supply.wood, woodBefore, "the free room costs nothing");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("D087"));
    assert.equal(roomCount(owner(loaded)), 6);
  });
  assert.deepEqual(errors, []);
});
