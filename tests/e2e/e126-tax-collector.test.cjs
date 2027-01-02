"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  RENOVATE, driveQuiet, openHand, playOccupation, richOccupation, start,
} = require("./support/verify-batch25.cjs");
const {loadSaveText} = require("./support/verify-batch2.cjs");

// E126 収税官 (Tax Collector): once in a stone house, at the start of each
// round choose one of 2 wood, 2 clay, 1 reed, or 1 stone.
test("E126: a stone house offers the four-way round-start resource choice", {
  timeout: 300000,
}, async t => {
  const ctx = await start(t, {
    players: 2,
    cardIds: ["E126", "E2E_SETUP_E126"],
    definitions: {E2E_SETUP_E126: richOccupation("E2E_SETUP_E126")},
  });
  const {api, errors} = ctx;
  let view = await openHand(ctx, "E2E_SETUP_E126", "E126");
  view = await playOccupation(ctx, "E126");
  assert.ok(view.public.players[0].played_cards.includes("E126"));
  for (const house of ["clay", "stone"]) {
    view = await driveQuiet(api, view,
      v => v.legal.includes("house_redevelopment") && v.public.active_player === 0 &&
        v.public.workers_placed[0] < v.public.work_quota[0]);
    view = await api("/api/play", {space: "house_redevelopment", detail: RENOVATE});
    assert.equal(view.public.players[0].house, house);
    if (house === "clay") {
      const clayRound = view.public.round;
      view = await driveQuiet(api, view, v => v.public.round > clayRound);
      assert.notEqual(view.decision?.source_card, "E126", "clay house does not trigger");
    }
  }
  const round = view.public.round;
  view = await driveQuiet(api, view, v => v.public.round > round);
  assert.ok(view.decision && view.decision.source_card === "E126" && view.decision.options?.length === 4,
    "the round start offers the E126 choice of 2 wood, 2 clay, 1 reed, or 1 stone");
  const offer = view.decision;
  const options = [
    {index: 0, good: "wood", amount: 2},
    {index: 1, good: "clay", amount: 2},
    {index: 2, good: "reed", amount: 1},
    {index: 3, good: "stone", amount: 1},
  ];
  assert.equal(offer.type, "e126_resource_choice");
  assert.deepEqual(offer.options, options);
  assert.equal(offer.player, 0);
  const raw = (await api("/api/save", {})).save_text;
  const before = {...view.public.players[0].supply};
  for (const invalid of [
    {decision_id: offer.decision_id + 1, option_index: 0},
    {decision_id: offer.decision_id, option_index: 4},
    {decision_id: offer.decision_id, option_index: -1},
    {decision_id: offer.decision_id, decline: true},
  ]) {
    const response = await ctx.page.request.post(new URL("/api/decision", ctx.page.url()).href, {data: invalid});
    assert.equal(response.ok(), false, JSON.stringify(invalid));
    assert.equal((await api("/api/save", {})).save_text, raw, "bad response is atomic");
  }
  for (const option of options) {
    const restored = await loadSaveText(ctx, raw);
    assert.deepEqual(restored.decision, offer);
    await ctx.reload();
    assert.equal(await ctx.page.locator("#actions button[id^=e126Choice_]").count(), 4);
    const resolution = await ctx.uiPost("/api/decision", () => ctx.page.locator("#e126Choice_" + option.index).click());
    assert.equal(resolution.ok, true, resolution.text);
    const after = resolution.view;
    assert.equal(after.decision?.source_card === "E126", false);
    for (const good of ["wood", "clay", "reed", "stone"]) {
      assert.equal(after.public.players[0].supply[good] - before[good],
        good === option.good ? option.amount : 0, "only selected printed gain");
    }
    const saved = (await api("/api/save", {})).save_text;
    const replay = await loadSaveText(ctx, saved);
    assert.deepEqual(replay.public, after.public);
    assert.equal((await api("/api/save", {})).save_text, saved, "canonical replay and re-save");
  }
  // Next real round offers once more, before any human placement.
  const playedRound = (await loadSaveText(ctx, raw)).public.round;
  await ctx.reload();
  const paid = await ctx.uiPost("/api/decision", () => ctx.page.locator("#e126Choice_2").click());
  assert.equal(paid.ok, true, paid.text);
  const next = await driveQuiet(api, paid.view, v => v.public.round > playedRound);
  assert.equal(next.decision?.source_card, "E126");
  assert.deepEqual(next.decision.options, options);
  assert.equal(next.public.workers_placed[0], 0);
  assert.deepEqual(errors, []);
});
