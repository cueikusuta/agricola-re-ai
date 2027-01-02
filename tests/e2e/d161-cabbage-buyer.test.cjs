"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {openBrowser, client} = require("./optional-choice-helpers.cjs");
const {
  finishHarvest,
  idleAction,
  loadSaveText,
  playOccupation,
  safe,
  start,
} = require("./support/verify-batch7.cjs");

const OFFER_TYPE = "d161_cabbage_buyer";
const PRICE_BY_SIZE = {None: 3, Minor: 2, Major: 1};

function owner(view) {
  return view.public.players[0];
}

function food(player) {
  return player.supply.food ?? 0;
}

function vegetables(player) {
  return player.supply.vegetable ?? 0;
}

// Drive real seeded play until a CPU renovation opens the human owner's D161
// purchase. The owner never renovates here: it gathers food on Day Laborer
// until the cheapest printed price (1 food) is payable, and otherwise uses
// non-renovation setup spaces.
async function driveToOffer(ctx, initial) {
  let view = initial;
  for (let step = 0; step < 600; step++) {
    if (view.decision?.type === OFFER_TYPE) return view;
    if (view.decision) {
      throw new Error(`unexpected decision ${view.decision.type} before D161`);
    }
    if (view.harvest) {
      view = await finishHarvest(ctx.api, view);
      continue;
    }
    if (view.public.finished) {
      throw new Error("game finished before a CPU renovation opened D161");
    }
    const action = food(owner(view)) < 3 && view.legal.includes("day_laborer")
      ? ["day_laborer", "None"]
      : safe(view) ?? idleAction(view);
    assert.ok(action, `no non-renovation setup action at round ${view.public.round}`);
    view = await ctx.api("/api/play", {space: action[0], detail: action[1] ?? "None"});
  }
  throw new Error("no CPU renovation produced a D161 owner offer");
}

async function clickDecision(ctx, selector, expected) {
  const [response] = await Promise.all([
    ctx.page.waitForResponse(response =>
      new URL(response.url()).pathname === "/api/decision"
      && response.request().method() === "POST"),
    ctx.page.locator(selector).click(),
  ]);
  const text = await response.text();
  assert.equal(response.ok(), true, text);
  assert.deepEqual(response.request().postDataJSON(), expected);
  await ctx.page.waitForFunction(() => !busy);
  return JSON.parse(text);
}

// D161 is a 4-player card. The browser deal is seeded, so the 4-player
// positive case is checked across seeds, while 2/3 players never see it.
test("D161: 4-player only in the Web implemented deal pool", {
  timeout: 300000,
}, async t => {
  const {page, errors} = await openBrowser(t);
  const ui = client(page);
  for (const players of [2, 3]) {
    for (let seed = 1; seed <= 10; seed++) {
      const view = await ui.api("/api/new", {players, seed, budget: 1, preset: "implemented"});
      const cardIds = view.card_definitions.map(card => card.id);
      assert.ok(!cardIds.includes("D161"),
        `D161 stays out of the ${players}-player implemented deal (seed ${seed})`);
    }
  }
  let seenInFour = false;
  for (let seed = 1; seed <= 30 && !seenInFour; seed++) {
    const view = await ui.api("/api/new", {players: 4, seed, budget: 1, preset: "implemented"});
    seenInFour = view.card_definitions.some(card => card.id === "D161");
  }
  assert.ok(seenInFour, "D161 enters the 4-player implemented deal for some seed");
  assert.deepEqual(errors, []);
});

// Rendered buy and decline answers from a real CPU renovation, with a paused
// save restored before the answer. Both paths use the same printed price.
test("D161: rendered owner buy/decline from a real CPU renovation, with save restore", {
  timeout: 600000,
}, async t => {
  for (const accept of [false, true]) {
    const ctx = await start(t, {players: 4, cardIds: ["D161"]});
    let view = await playOccupation(ctx, "D161");
    assert.ok(owner(view).played_cards.includes("D161"));
    view = await driveToOffer(ctx, view);

    const decision = view.decision;
    assert.equal(decision.player, 0, "the D161 owner is the human seat");
    assert.equal(decision.source_card, "D161");
    assert.equal(decision.vegetable, 1);
    assert.equal(decision.price, PRICE_BY_SIZE[decision.improvement_size],
      "the price follows the built improvement size");
    assert.ok(food(owner(view)) >= decision.price, "the offer only opens when payable");

    const saved = await ctx.api("/api/save", {});
    await ctx.reload();
    const selector = accept ? "#d161Choice_true" : "#d161Choice_false";
    await ctx.page.locator(selector).waitFor({state: "visible"});
    const answered = await clickDecision(ctx, selector, {
      decision_id: decision.decision_id,
      accept,
    });
    const paid = accept ? decision.price : 0;
    assert.equal(food(owner(answered)), food(owner(view)) - paid, "exact food payment");
    assert.equal(
      vegetables(owner(answered)),
      vegetables(owner(view)) + (accept ? 1 : 0),
      "exactly one vegetable on purchase, none on decline",
    );

    const restored = await loadSaveText(ctx, saved.save_text);
    assert.equal(restored.decision?.type, OFFER_TYPE, "the paused save restores the offer");
    assert.deepEqual(restored.public, view.public, "save/replay reaches the identical offer");
    assert.deepEqual(ctx.errors, []);
  }
});
