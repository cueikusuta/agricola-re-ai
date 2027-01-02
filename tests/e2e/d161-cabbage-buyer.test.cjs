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
const PRICE_BY_RECEIPT_KIND = {none: 3, minor: 2, major: 1};

function owner(view) {
  return view.public.players[0];
}

function food(player) {
  return player.supply.food ?? 0;
}

function vegetables(player) {
  return player.supply.vegetable ?? 0;
}

// Independently derive the expected D161 price from the actual logged
// HouseRedevelopment action detail rather than trusting decision.price or
// decision.improvement_size.
function independentPriceFromSave(saveText, actorSeat) {
  const parsed = JSON.parse(saveText);
  const continuation = parsed.game?.pending?.continuation;
  if (continuation?.kind === "free_renovation") {
    const actor = parsed.game.public.players[actorSeat];
    assert.notEqual(actor.house, "wood", "actor house must have renovated");
    return {expectedReceiptKind: "none", expectedPrice: 3, detail: null};
  }
  const events = parsed.game?.log?.events ?? [];
  const pendingAction = continuation?.completion?.action;
  const lastRenovate = pendingAction?.space === "house_redevelopment"
    ? pendingAction
    : [...events].reverse()
      .map(event => event.payload?.Work?.action ?? event.payload?.action)
      .find(action => action?.space === "house_redevelopment");
  assert.ok(lastRenovate, "renovation action must be present in continuation or Work log");
  const detail = lastRenovate.detail;
  let expectedReceiptKind = "none";
  if (detail && typeof detail === "object") {
    if ("RenovateAndPlayMinor" in detail) {
      expectedReceiptKind = "minor";
    } else if ("Renovate" in detail && detail.Renovate.bonus_improvement != null) {
      expectedReceiptKind = "major";
    } else if ("RenovateDetailed" in detail && detail.RenovateDetailed.bonus_improvement != null) {
      expectedReceiptKind = "major";
    }
  }
  const actor = parsed.game.public.players[actorSeat];
  assert.notEqual(actor.house, "wood", "actor house must have renovated");
  return {
    expectedReceiptKind,
    expectedPrice: PRICE_BY_RECEIPT_KIND[expectedReceiptKind],
    detail,
  };
}

// Drive real seeded play until a CPU renovation opens the human owner's D161
// purchase. The owner never renovates here: it gathers food on Day Laborer
// until the highest printed price (3 food) is payable, and otherwise uses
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

// D161 stays held out of the shared implemented deal pool for every player
// count: the live renovation path is verified by explicit card sets (below),
// while pool inclusion is a separate change that keeps the existing hold.
test("D161: held out of the implemented deal pool for 2/3/4 players", {
  timeout: 300000,
}, async t => {
  const {page, errors} = await openBrowser(t);
  const ui = client(page);
  for (const players of [2, 3, 4]) {
    for (let seed = 1; seed <= 10; seed++) {
      const view = await ui.api("/api/new", {players, seed, budget: 1, preset: "implemented"});
      const cardIds = view.card_definitions.map(card => card.id);
      assert.ok(!cardIds.includes("D161"),
        `D161 stays out of the ${players}-player implemented deal (seed ${seed})`);
    }
  }
  assert.deepEqual(errors, []);
});

// Rendered buy and decline answers from a real CPU renovation, verifying the
// price independently against the actual logged renovation action, plus BOTH
// pre-answer and post-answer save/replay restoration.
test("D161: rendered owner buy/decline from a real CPU renovation, with pre/post-answer save replay", {
  timeout: 600000,
}, async t => {
  for (const accept of [false, true]) {
    // D161 は通常配布 pool から held のまま（pool 解除なし）。controlled card definition
    // を definitions で注入し、真正に配札・プレイできるようにする（D053 茶屋 E2E と同パターン）。
    const ctx = await start(t, {players: 4, cardIds: ["D161"], definitions: {
      D161: {id: "D161", kind: "occupation", cost: [], points: 0, effects: []},
    }});
    let view = await playOccupation(ctx, "D161");
    assert.ok(owner(view).played_cards.includes("D161"));
    view = await driveToOffer(ctx, view);

    const decision = view.decision;
    assert.equal(decision.player, 0, "the D161 owner is the human seat");
    assert.equal(decision.source_card, "D161");
    assert.equal(decision.vegetable, 1);

    const pausedSave = await ctx.api("/api/save", {});
    const independent = independentPriceFromSave(pausedSave.save_text, decision.actor_seat);
    assert.equal(
      decision.improvement_receipt?.kind,
      independent.expectedReceiptKind,
      "frozen receipt matches actual executed renovation detail",
    );
    assert.equal(
      decision.price,
      independent.expectedPrice,
      "price matches the independent logged renovation detail",
    );
    assert.notEqual(decision.from_house, decision.to_house, "house material actually changed");
    assert.ok(food(owner(view)) >= decision.price, "the offer only opens when payable");

    await ctx.reload();
    const selector = accept ? "#d161Choice_true" : "#d161Choice_false";
    await ctx.page.locator(selector).waitFor({state: "visible"});
    const answered = await clickDecision(ctx, selector, {
      decision_id: decision.decision_id,
      accept,
    });
    const paid = accept ? independent.expectedPrice : 0;
    assert.equal(food(owner(answered)), food(owner(view)) - paid, "exact food payment");
    assert.equal(
      vegetables(owner(answered)),
      vegetables(owner(view)) + (accept ? 1 : 0),
      "exactly one vegetable on purchase, none on decline",
    );
    assert.notEqual(answered.decision?.type, OFFER_TYPE, "no duplicate D161 offer after answer");

    // Post-answer save -> canonical load/replay -> identical public state.
    const postSave = await ctx.api("/api/save", {});
    const replayedPost = await loadSaveText(ctx, postSave.save_text);
    assert.deepEqual(replayedPost.public, answered.public, "post-answer save/replay matches");
    assert.notEqual(replayedPost.decision?.type, OFFER_TYPE, "no duplicate D161 offer on replay");

    // Pre-answer paused save still restores the identical offer.
    const restoredPaused = await loadSaveText(ctx, pausedSave.save_text);
    assert.equal(restoredPaused.decision?.type, OFFER_TYPE, "the paused save restores the offer");
    assert.deepEqual(restoredPaused.public, view.public, "paused save/replay matches the offer");
    assert.deepEqual(ctx.errors, []);
  }
});
