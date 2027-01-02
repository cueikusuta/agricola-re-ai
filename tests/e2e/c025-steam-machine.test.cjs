"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  advanceUntil,
  playMinor,
  playOccupation,
  prepare,
  saveReload,
  setupOccupation,
} = require("./support/verify.cjs");
const {finishHarvest} = require("./optional-choice-helpers.cjs");

const NON_ACCUM_SPACES = [
  "day_laborer",
  "resource_market",
  "meeting_place",
  "vegetable_seeds",
];

async function advanceSafe(api, view, done, maxSteps = 200) {
  let current = view;
  for (let step = 0; step < maxSteps; step++) {
    if (current.harvest) {
      current = await finishHarvest(api, current);
      continue;
    }
    if (current.decision) {
      throw new Error(`unexpected decision ${current.decision.type} during C025 setup`);
    }
    if (done(current)) return current;
    if (current.public.finished) {
      throw new Error("game finished before reaching the requested state");
    }
    const space = NON_ACCUM_SPACES.find(id => current.legal.includes(id));
    if (space) {
      current = await api("/api/play", {space, detail: "None"});
      continue;
    }
    const fallback = [
      "clay_pit",
      "reed_bank",
      "fishing",
      "forest",
    ].find(id => current.legal.includes(id));
    assert.ok(fallback, `no safe action at round ${current.public.round}`);
    current = await api("/api/play", {space: fallback, detail: "None"});
  }
  throw new Error("C025 setup did not reach the requested state within the step budget");
}

test("C025: Steam Machine bakes explicit allocation on last accumulation space and chains C061", {
  timeout: 120000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C025", {wood: 2, clay: 4, stone: 1, grain: 2, food: 12});
  const ctx = await prepare(t, ["C025", "C061", setup], ["C025", "C061", "E2E_SETUP_C025"]);
  const {page, errors, api, reload} = ctx;
  await reload();
  let view = await playOccupation(api, page, ctx, "E2E_SETUP_C025");
  view = await advanceUntil(api, view, v => v.legal.includes("meeting_place") && !v.decision);
  view = await playMinor(api, page, ctx, "C025");
  assert.ok(view.public.players[0].played_cards.includes("C025"));

  // Play C061 (1 clay) on a later meeting_place visit.
  view = await advanceSafe(api, view, v => v.legal.includes("meeting_place") && !v.decision);
  view = await playMinor(api, page, ctx, "C061");
  assert.ok(view.public.players[0].played_cards.includes("C061"));

  // Buy ClayOven (3 clay + 1 stone) with instant_bake=0.
  view = await advanceSafe(api, view, v => v.legal.includes("major_improvement") && !v.decision);
  view = await api("/api/play", {
    space: "major_improvement",
    detail: {Buy: {improvement: "clay_oven", instant_bake: 0}},
  });
  assert.ok(view.public.players[0].improvements.includes("clay_oven"));

  // Use a non-final accumulation space first: C025 must NOT trigger.
  view = await advanceSafe(api, view, v =>
    v.public.workers_placed[0] + 1 < v.public.work_quota[0]
      && ["forest", "clay_pit", "reed_bank", "fishing"].some(s => v.legal.includes(s))
      && !v.decision);
  const nonLastSpace = ["forest", "clay_pit", "reed_bank", "fishing"].find(s => view.legal.includes(s));
  const notLast = await api("/api/play", {space: nonLastSpace, detail: "None"});
  assert.equal(notLast.decision, null, "C025 must not trigger on a non-last accumulation space");
  view = notLast;

  // Reach the owner's last worker of a round with Forest available and 2 grain.
  view = await advanceSafe(api, view, v =>
    v.public.workers_placed[0] + 1 === v.public.work_quota[0]
      && v.legal.includes("forest")
      && v.public.players[0].supply.grain === 2
      && !v.decision);

  const before = view.public.players[0];
  await reload();
  await ctx.openSpace("forest");
  const placed = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(placed.ok, true, placed.text);
  const grant = placed.view.decision;
  assert.equal(grant?.type, "registered_bake_grant", "C025 must offer registered_bake_grant");
  assert.equal(grant.source_card, "C025");
  assert.equal(grant.can_accept, true);
  assert.equal(grant.optional, true);

  // Allocate exactly 1 grain to ClayOven (+5 food, leaving 1 grain for C061).
  await page.getByRole("button", {name: "使う窯を選ぶ"}).click();
  assert.match(await page.locator("#editorTitle").textContent(), /：パン焼き$/);
  assert.equal(await page.locator("#typedBake0").getAttribute("max"), "1");
  await page.locator("#typedBake0").fill("1");
  const baked = await ctx.uiPost("/api/decision", () => page.locator("#confirm").click());
  assert.equal(baked.ok, true, baked.text);

  // C061 Beer Stein must follow immediately while 1 grain remains.
  const exchange = baked.view.decision;
  assert.equal(exchange?.type, "after_bake_bread_optional_exchange", "C061 must chain after C025 bake");
  assert.equal(exchange.source_card, "C061");
  const exchanged = await ctx.uiPost("/api/decision", () => page.locator("#afterBakeExchangeAccept").click());
  assert.equal(exchanged.ok, true, exchanged.text);

  const snapshot = exchanged.view.harvest ? exchanged.view.harvest.preview : exchanged.view.public;
  assert.equal(snapshot.players[0].supply.grain, before.supply.grain - 2);
  assert.equal(snapshot.players[0].supply.food, before.supply.food + 7);
  assert.equal(snapshot.players[0].bonus_points, (before.bonus_points ?? 0) + 1);

  const settled = exchanged.view.harvest
    ? await finishHarvest(api, exchanged.view)
    : exchanged.view;
  const restored = await saveReload(page);
  assert.deepEqual(restored.view.public.players[0].supply, settled.public.players[0].supply);
  assert.equal(restored.view.public.players[0].bonus_points, settled.public.players[0].bonus_points);
  assert.deepEqual(errors, []);
});
