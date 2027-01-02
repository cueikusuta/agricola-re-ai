"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, filler, playOccupation, richSetup, saveReload, start,
} = require("./support/verify-batch20.cjs");

test("D096: Furnisher gains 2 wood on play and offers a wood-discounted improvement after a room build", {
  timeout: 300000,
}, async t => {
  const setup = richSetup("E2E_SETUP_D096");
  const minor = {
    id: "M1", kind: "minor_improvement", cost: [["wood", 1]], points: 0, effects: [],
  };
  const ctx = await start(t, {
    players: 2,
    cardIds: ["D096", "E2E_SETUP_D096", "M1"],
    definitions: {E2E_SETUP_D096: setup, M1: minor},
  });
  const {api, page, errors} = ctx;
  const choose = filler(["lessons", "meeting_place", "farm_expansion"]);
  let view = await playOccupation(ctx, "E2E_SETUP_D096");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.round >= 2 && v.hand.includes("D096") && !v.decision && !v.harvest,
    choose, 600);
  const beforeCard = view.public.players[0];
  view = await playOccupation(ctx, "D096");
  const afterCard = view.public.players[0];
  assert.ok(afterCard.played_cards.includes("D096"));
  assert.equal(afterCard.supply.wood - beforeCard.supply.wood, 2,
    "Furnisher grants 2 wood on play");
  view = await driveUntil(api, view,
    v => v.legal.includes("farm_expansion") && v.public.active_player === 0 &&
      (v.detail_hints?.farm_expansion?.room_cells ?? []).length > 0 &&
      !v.decision && !v.harvest,
    choose, 600);
  const roomCell = view.detail_hints.farm_expansion.room_cells[0];
  view = await api("/api/play", {
    space: "farm_expansion",
    detail: {Build: {rooms: [roomCell], stables: []}},
  });
  assert.equal(view.decision?.type, "major_or_minor_improvement",
    "Furnisher offers an improvement action after building a room");
  assert.equal(view.decision.source_card, "D096");
  const m1Option = view.decision.options.find(option => option.card_id === "M1");
  assert.ok(m1Option, "M1 is offered among the discounted improvements");
  const beforeChoice = view.public.players[0];
  const optionIndex = view.decision.options.indexOf(m1Option);
  await page.reload();
  await page.waitForFunction(() => state?.decision?.type === "major_or_minor_improvement" && !busy);
  const button = page.locator("#actions button", {hasText: "M1"});
  assert.equal(await button.count() > 0, true, "the browser offers the M1 button");
  const resolved = await ctx.uiPost("/api/decision", () => button.first().click());
  assert.equal(resolved.ok, true, resolved.text);
  const afterChoice = resolved.view.public.players[0];
  assert.ok(afterChoice.played_cards.includes("M1"), "M1 is played through the Furnisher offer");
  assert.equal(afterChoice.supply.wood, beforeChoice.supply.wood,
    "M1's 1-wood cost is discounted to zero");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("M1"));
  });
  assert.deepEqual(errors, []);
});
