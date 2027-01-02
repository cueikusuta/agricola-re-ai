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

// The injected D161 must carry the real registry effect (src/cards/band_d.rs):
// the renovation interrupt dispatch reads the played definition's effects
// (src/card_events/dispatch/construction.rs), so an empty-effects placeholder
// can never open the owner's purchase.
const D161_DEFINITION = {
  id: "D161",
  kind: "occupation",
  cost: [],
  points: 0,
  effects: [{OtherPlayerInterruptCard: {kind: "d161_cabbage_buyer"}}],
};

// Inert high-round fillers deal a real 7+7 hand per seat; only D161 matters.
function d161GameDefinitions() {
  const fillers = kind => Array.from({length: 28}, (_, index) => ({
    id: `E2E_${kind}_${index}`,
    kind,
    cost: [],
    points: 0,
    effects: [{Prerequisite: {rule: {minimum_round: 14}}}],
  }));
  return [D161_DEFINITION, ...fillers("occupation"), ...fillers("minor_improvement")];
}

async function startSeedGame(t, seed) {
  const {page, errors} = await openBrowser(t, {deferLoad: true});
  const ui = client(page);
  const view = await ui.api("/api/new", {
    players: 4,
    seed,
    budget: 1,
    card_set: {definitions: d161GameDefinitions()},
  });
  return {page, errors, ...ui, view};
}

// The human stays off every wood/clay/reed/stone/vegetable/grain space so the
// CPU seats can actually gather the 1 reed + 1 clay per room a renovation
// needs; Day Laborer/Fishing/Traveling Players only convert into food.
const HUMAN_SETUP_SPACES = ["day_laborer", "fishing", "traveling_players", "meeting_place"];

function nonCompetingAction(view) {
  const space = HUMAN_SETUP_SPACES.find(id => view.legal.includes(id));
  return space ? [space, "None"] : safe(view) ?? idleAction(view);
}

// Drive real seeded play until a CPU renovation opens the human owner's D161
// purchase. The owner never renovates and never competes for renovation
// materials: it only banks food and fills its worker quota on food spaces.
// Returns null when the game ends without any CPU renovation, so the caller
// can move on to the next seed.
async function driveToCpuRenovationOffer(ctx, initial) {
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
      return null;
    }
    const action = nonCompetingAction(view);
    assert.ok(action, `no non-renovation setup action at round ${view.public.round}`);
    view = await ctx.api("/api/play", {space: action[0], detail: action[1] ?? "None"});
  }
  return null;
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
  // Deterministic seed scan: the human must hold D161, and a real CPU
  // renovation (never the owner's own) must open the purchase. CPUs rank
  // HouseRedevelopment high only from round 11 (src/policy.rs), so a seed
  // whose game ends quietly is skipped and the next seed is tried. Both
  // accept branches then replay exactly the found seed and reach the same
  // offer through the identical deal and CPU play.
  let scanned = null;
  for (let seed = 1; seed <= 60 && !scanned; seed++) {
    const probe = await startSeedGame(t, seed);
    if (!probe.view.hand.includes("D161")) continue;
    const played = await playOccupation(probe, "D161");
    assert.ok(owner(played).played_cards.includes("D161"));
    const offered = await driveToCpuRenovationOffer(probe, played);
    if (offered) scanned = {seed};
  }
  assert.ok(scanned, "a CPU renovation must open D161 within the scanned seeds");

  for (const accept of [false, true]) {
    // D161 は通常配布 pool から held のまま（pool 解除なし）。実レジストリ効果を持つ
    // controlled definition で真正に配札・プレイする（D053 茶屋 E2E と同パターン）。
    const ctx = await startSeedGame(t, scanned.seed);
    assert.ok(ctx.view.hand.includes("D161"));
    let view = await playOccupation(ctx, "D161");
    assert.ok(owner(view).played_cards.includes("D161"));
    view = await driveToCpuRenovationOffer(ctx, view);
    assert.ok(view, "the replayed seed reaches the identical D161 offer");

    const decision = view.decision;
    assert.equal(decision.player, 0, "the D161 owner is the human seat");
    assert.equal(decision.source_card, "D161");
    assert.equal(decision.vegetable, 1);
    assert.notEqual(decision.actor_seat, 0, "the renovating actor is a CPU seat");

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
