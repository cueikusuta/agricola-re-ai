"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {openBrowser, client} = require("./optional-choice-helpers.cjs");
const {
  BASE,
  finishHarvest,
  idleAction,
  loadSaveText,
  playOccupation,
  safe,
  saveReload,
  start,
  woodAction,
} = require("./support/verify-batch7.cjs");
const {CUSTOM_CARD_DEFINITIONS} = require("./card-batch3-helpers.cjs");

const OFFER_TYPE = "c153_pattern_maker_exchange";
const CUSTOM_DEFINITIONS = {C153: CUSTOM_CARD_DEFINITIONS.C153};

function owner(view) {
  return view.public.players[0];
}

function resource(player, good) {
  // Supply uses serde's zero-omission defaults; an absent resource is zero.
  return player.supply[good] ?? 0;
}

function assertOwnerAnswer(before, after, confirmed) {
  const expected = confirmed ? 1 : 0;
  assert.equal(resource(after, "wood"), resource(before, "wood") - 2 * expected);
  assert.equal(resource(after, "grain"), resource(before, "grain") + expected);
  assert.equal(resource(after, "food"), resource(before, "food") + expected);
  assert.equal(after.bonus_points ?? 0, (before.bonus_points ?? 0) + expected);
}

async function driveToOffer(ctx, initial) {
  let view = initial;
  for (let step = 0; step < 600; step++) {
    if (view.decision?.type === OFFER_TYPE) return view;
    if (view.decision) {
      throw new Error(`unexpected decision ${view.decision.type} before C153`);
    }
    if (view.harvest) {
      view = await finishHarvest(ctx.api, view);
      continue;
    }
    if (view.public.finished) {
      throw new Error("game finished before another seat renovated with C153 in play");
    }

    // Do not renovate with the human owner. CPU seats continue after every
    // human action; gather the owner's exact payment first, then use only
    // non-renovation setup spaces while waiting for a real CPU receipt.
    const action = resource(owner(view), "wood") < 2
      ? woodAction(view) ?? safe(view) ?? idleAction(view)
      : safe(view) ?? idleAction(view);
    assert.ok(action, `no non-renovation setup action at round ${view.public.round}`);
    view = await ctx.api("/api/play", {space: action[0], detail: action[1] ?? "None"});
  }
  throw new Error("no CPU renovation produced a C153 owner offer");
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

// Keep the distribution exclusion as a separate browser contract. The
// interactive scenario below seats C153 explicitly; it does not enable the
// normal implemented pool.
test("C153: stays out of the Web implemented deal pool for 2/3/4 players", {
  timeout: 120000,
}, async t => {
  const {page, errors} = await openBrowser(t);
  const ui = client(page);
  for (const players of [2, 3, 4]) {
    const view = await ui.api("/api/new", {players, seed: 1, budget: 1, preset: "implemented"});
    const cardIds = view.card_definitions.map(card => card.id);
    assert.ok(!cardIds.includes("C153"),
      `C153 stays held out of the ${players}-player implemented pool`);
  }
  assert.deepEqual(errors, []);
});

test("C153: rendered owner decline/accept and raw paused-save replay", {
  timeout: 300000,
}, async t => {
  const ctx = await start(t, {
    players: 4,
    cardIds: ["C153"],
    definitions: CUSTOM_DEFINITIONS,
  });
  let view = await playOccupation(ctx, "C153");
  assert.ok(view.public.players[0].played_cards.includes("C153"));
  view = await driveToOffer(ctx, view);

  const decision = view.decision;
  assert.equal(decision.player, 0, "the C153 owner is the human seat");
  assert.notEqual(decision.actor_seat, 0, "only another seat's renovation triggers C153");
  assert.notEqual(decision.from_house, decision.to_house);
  assert.equal(decision.source_card, "C153");
  assert.equal(decision.wood_cost, 2);
  assert.equal(decision.grain, 1);
  assert.equal(decision.food, 1);
  assert.equal(decision.bonus_points, 1);
  assert.ok(resource(owner(view), "wood") >= 2);

  // Save the exact paused offer, not a pre-action state. Both answers start
  // from this same actor/from/to receipt.
  const saved = await ctx.api("/api/save", {});
  assert.equal(typeof saved.save_text, "string");

  const stale = await ctx.page.request.post(new URL("/api/decision", BASE).href, {
    data: {decision_id: decision.decision_id + 1, confirmed: true},
  });
  assert.equal(stale.ok(), false, "a stale decision id must be rejected");

  await ctx.reload();
  await ctx.page.locator("#c153ExchangeDecline").waitFor({state: "visible"});
  const declined = await clickDecision(ctx, "#c153ExchangeDecline", {
    decision_id: decision.decision_id,
    confirmed: false,
  });
  assertOwnerAnswer(owner(view), owner(declined), false);

  const restored = await loadSaveText(ctx, saved.save_text);
  assert.equal(restored.decision?.type, OFFER_TYPE, "the paused save restores C153");
  assert.deepEqual(restored.public, view.public, "save/replay reaches the identical offer");
  await ctx.page.locator("#c153ExchangeAccept").waitFor({state: "visible"});
  const accepted = await clickDecision(ctx, "#c153ExchangeAccept", {
    decision_id: restored.decision.decision_id,
    confirmed: true,
  });
  assertOwnerAnswer(owner(view), owner(accepted), true);

  await saveReload(ctx, loaded => {
    assertOwnerAnswer(owner(view), owner(loaded), true);
  });
  assert.deepEqual(ctx.errors, []);
});
