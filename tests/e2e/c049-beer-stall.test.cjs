"use strict";

// C049 ビール屋台 (Beer Stall): the printed feeding exchange through the real
// browser UI.
//
// Printed text (data/bga-card-base-ledger.csv row C049, card_text):
// 「各収穫の食料供給フェイズで、柵で囲まれていない空の厩1つにつき、
// 小麦1を食料5に交換できる。」
//
// The engine already settles `FeedingPlan::c049_buys` (src/harvest.rs), but the
// ordinary Web feeding form had no control for it, so a human owner always
// submitted the default decline. This case drives the real browser to a
// round-four feeding pause with two empty stables and answers through the
// rendered form (`#c049Buys`), exactly as a person would.
//
// Like the other browser cases in this directory (a062-beer-keg and friends),
// the table is reached quickly through a test-only setup card. The
// "ordinary actions only" evidence for the same rule is in
// tests/c049_beer_stall_web.rs, which builds every precondition with real
// placements inside the Web session itself.

const assert = require("node:assert/strict");
const fs = require("node:fs");
const {test} = require("node:test");
const {finishHarvestApi, idleAction, playMinor, playOccupation, start} =
  require("./support/verify-batch2.cjs");

const CARD = "C049";
const SETUP = "E2E_SETUP_C049";

/// Progress notes for CI triage. The node test reporter prefixes test output
/// with `# `, so a workflow command never reaches the runner; the job summary
/// file is the channel that survives a browser failure.
function note(step) {
  console.log(`C049e2e: ${step}`);
  const path = process.env.GITHUB_STEP_SUMMARY;
  if (!path) return;
  try {
    fs.appendFileSync(path, `- C049e2e: ${step}\n`);
  } catch {
    // A read-only summary must never mask the test result.
  }
}

function unfencedEmptyStables(player) {
  return player.farm.filter(
    cell => cell.stable && cell.tile === "Empty" && !cell.stable_animal,
  ).length;
}

/// Plays idle placements until `wanted` holds, then runs `act`; a harvest other
/// than the feeding pause is answered so the setup keeps moving.
async function playUntil(api, view, wanted, act, steps = 120) {
  for (let step = 0; step < steps; step++) {
    if (view.harvest) {
      if (view.harvest.phase === "feeding") return view;
      view = await finishHarvestApi(api, view);
      continue;
    }
    if (view.decision) throw new Error(`unexpected decision ${view.decision.type}`);
    if (view.public.finished) throw new Error("game finished during setup");
    if (wanted(view)) return act(view);
    const action = idleAction(view);
    assert.ok(action, `no idle action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
  }
  throw new Error("the round-four feeding pause was not reached");
}

/// A two-stable round-four table with grain in hand.
async function openFeedingOffer(t) {
  const setup = {
    id: SETUP, kind: "occupation", cost: [], points: 0,
    effects: [
      {OnPlayGain: {good: "wood", amount: 8}},
      {OnPlayGain: {good: "food", amount: 12}},
      {OnPlayGain: {good: "grain", amount: 4}},
    ],
  };
  const ctx = await start(t, {cardIds: [CARD, SETUP], definitions: {[SETUP]: setup}});
  const {api} = ctx;
  let view = await playOccupation(ctx, SETUP);
  view = await playUntil(api, view, v => v.legal.includes("meeting_place"), async v => v);
  view = await playMinor(ctx, CARD);
  assert.ok(view.public.players[0].played_cards.includes(CARD), "C049 is played at the Meeting Place");
  view = await playUntil(api, view, v => v.legal.includes("farm_expansion"), async v => {
    const cells = v.public.players[0].farm
      .map((cell, index) => ({cell, index}))
      .filter(({cell}) => cell.tile === "Empty" && !cell.stable)
      .map(({index}) => index);
    assert.ok(cells.length >= 2, "two empty farm cells are free for the stables");
    return api("/api/play", {
      space: "farm_expansion",
      detail: {Build: {rooms: [], stables: cells.slice(0, 2)}},
    });
  });
  view = await playUntil(api, view, () => false, async v => v);
  assert.equal(view.harvest?.phase, "feeding", "the round-four harvest asks for feeding");
  return {ctx, view};
}

test("C049: the feeding form converts grain for the empty stables", {
  timeout: 240000,
}, async t => {
  const {ctx, view} = await openFeedingOffer(t);
  const before = view.harvest.preview.players[0];
  const stables = unfencedEmptyStables(before);
  const units = Math.min(stables, before.supply.grain);
  note(`before feeding: stables ${stables} grain ${before.supply.grain} units ${units}`);
  assert.equal(stables, 2, "two empty stables stand outside fences");
  assert.ok(units >= 1, "grain is available for the exchange");
  assert.equal(
    view.feeding_hints?.c049_buys_max ?? 0,
    units,
    "the server quotes the ceiling the engine settles",
  );

  await ctx.reload();
  await ctx.page.getByRole("button", {name: "収穫の詳細を指定", exact: true}).click();
  const control = ctx.page.locator("#c049Buys");
  assert.equal(await control.count(), 1, "the feeding form offers the C049 exchange");
  assert.ok(
    await ctx.page.locator("label", {hasText: "ビール屋台"}).count() > 0,
    "the printed card is named in the form",
  );
  assert.deepEqual(
    await control.locator("option").evaluateAll(options => options.map(option => option.value)),
    Array.from({length: units + 1}, (_, index) => String(index)),
    `the form offers 0..${units} units`,
  );
  await control.selectOption(String(units));
  note(`selected ${units}`);
  const answer = await ctx.uiPost("/api/harvest", () => ctx.page.locator("#confirm").click());
  assert.equal(answer.ok, true, answer.text);
  assert.ok(answer.view.harvest, "the harvest continues with breeding");

  const finished = await finishHarvestApi(ctx.api, answer.view);
  const after = finished.public.players[0];
  assert.equal(finished.harvest ?? null, null, "the harvest finished");
  assert.equal(after.supply.grain, before.supply.grain - units, "1 grain is paid per stable");
  assert.equal(
    after.supply.food,
    before.supply.food + 5 * units - 4,
    "5 food are gained per stable and the four-food meal is still paid",
  );
  assert.equal(finished.public.round, 5, "the round-four harvest ended");
  assert.deepEqual(ctx.errors, []);
});

test("C049: declining the offer leaves grain and food alone", {
  timeout: 240000,
}, async t => {
  const {ctx, view} = await openFeedingOffer(t);
  const before = view.harvest.preview.players[0];
  assert.ok(unfencedEmptyStables(before) >= 1, "the offer exists to be declined");

  await ctx.reload();
  await ctx.page.getByRole("button", {name: "収穫の詳細を指定", exact: true}).click();
  const control = ctx.page.locator("#c049Buys");
  assert.equal(await control.count(), 1, "the feeding form offers the C049 exchange");
  assert.equal(await control.inputValue(), "0", "the form starts on the printed decline");
  const answer = await ctx.uiPost("/api/harvest", () => ctx.page.locator("#confirm").click());
  assert.equal(answer.ok, true, answer.text);

  const finished = await finishHarvestApi(ctx.api, answer.view);
  const after = finished.public.players[0];
  assert.equal(finished.harvest ?? null, null, "the harvest finished");
  assert.equal(after.supply.grain, before.supply.grain, "declining keeps every grain");
  assert.equal(after.supply.food, before.supply.food - 4, "only the meal is paid");
  assert.deepEqual(ctx.errors, []);
});
