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


// A final CPU renovation is staged before the last placement is committed.
// Find it through real seeded play, not by editing a save or assuming that
// merely being in a harvest round makes an offer a final-worker offer.
test("C153: actual final CPU renovation renders both answers before manual feeding and replay", {
  timeout: 300000,
}, async t => {
  const ctx = await start(t, {
    players: 4,
    cardIds: ["C153"],
    definitions: CUSTOM_DEFINITIONS,
  });
  const cardSet = ctx.deal.card_set;
  const orders = [
    ["day_laborer", "fishing", "grain_seeds", "copse", "grove", "forest", "traveling_players", "hollow", "clay_pit", "reed_bank"],
    ["traveling_players", "fishing", "day_laborer", "forest", "copse", "grove", "grain_seeds", "hollow", "reed_bank", "clay_pit"],
    ["grain_seeds", "day_laborer", "traveling_players", "grove", "copse", "forest", "fishing", "hollow", "clay_pit", "reed_bank"],
  ];
  const harvestRounds = [4, 7, 9, 11, 13];
  const traces = [];
  function finalOffer(view) {
    const p = view.public;
    return view.decision?.type === OFFER_TYPE
      && harvestRounds.includes(p.round)
      && p.active_player === view.decision.actor_seat
      && p.work_quota.reduce((a, b) => a + b, 0)
        - p.workers_placed.reduce((a, b) => a + b, 0) === 1
      && p.workers_placed[p.active_player] + 1 === p.work_quota[p.active_player]
      && p.players[p.active_player].house === view.decision.from_house;
  }
  async function run(seed, order, tape = null) {
    let view = await ctx.api("/api/new", {
      players: 4, seed, budget: 1, card_set: cardSet,
    });
    if (!view.hand.includes("C153")) return null;
    const recorded = [];
    for (let step = 0; step < 160; step++) {
      if (finalOffer(view)) return {view, tape: recorded, seed, order};
      if (view.public.finished) return null;
      if (view.public.round > 13) return null;
      if (view.harvest) {
        view = await finishHarvest(ctx.api, view);
        continue;
      }
      let request;
      if (view.decision) {
        assert.equal(view.decision.type, OFFER_TYPE, "only C153 is playable in the controlled deal");
        request = ["/api/decision", {decision_id: view.decision.decision_id, confirmed: false}];
      } else if (!owner(view).played_cards.includes("C153")
          && (view.legal.includes("lessons") || view.legal.includes("extra_lessons"))) {
        request = ["/api/play", {
          space: view.legal.includes("lessons") ? "lessons" : "extra_lessons",
          detail: {PlayOccupation: {card_id: "C153"}},
        }];
      } else {
        const space = (resource(owner(view), "wood") < 2
          ? ["forest", "copse", "grove"] : []).concat(order)
          .find(id => view.legal.includes(id));
        assert.ok(space, `no ordinary setup space in R${view.public.round}`);
        request = ["/api/play", {space, detail: "None"}];
      }
      if (tape) {
        const old = tape[recorded.length];
        assert.ok(old, "seeded action tape length");
        if (request[0] === "/api/decision") {
          assert.equal(old[0], request[0]);
          assert.equal(old[1].confirmed, request[1].confirmed);
        } else {
          assert.deepEqual(request, old, "seeded action tape");
        }
      }
      recorded.push(request);
      view = await ctx.api(...request);
    }
    return null;
  }

  let found;
  const scanStart = Date.now();
  // Same legal 7+7 deal definitions throughout; only the opening seed and
  // the human policy vary. No post-deal card or board mutation.
  const seeds = [ctx.seed, ...Array.from({length: 48}, (_, i) => i + 1)
    .filter(seed => seed !== ctx.seed)];
  for (const seed of seeds) {
    const result = await run(seed, orders[seed % orders.length]);
    traces.push(seed);
    if (result) { found = result; break; }
  }
  assert.ok(found, `no actual final CPU renovation with an affordable C153 (seeds ${traces.join(",")})`);
  t.diagnostic(`actual C153 final placement: seed=${found.seed}, R${found.view.public.round}, actor=${found.view.decision.actor_seat}`);
  t.diagnostic(`timing: seedScan=${Date.now() - scanStart}ms seedsTried=${traces.length}`);

  const replayStart = Date.now();
  for (const confirmed of [false, true]) {
    const reached = confirmed
      ? await run(found.seed, found.order, found.tape)
      : found;
    assert.ok(reached, "same seeded game must repeat the final offer");
    assert.deepEqual(reached.view.public, found.view.public);
    const before = reached.view;
    assert.ok(finalOffer(before));
    assert.equal(before.decision.player, 0);
    assert.notEqual(before.decision.actor_seat, 0);
    assert.ok(resource(owner(before), "wood") >= 2);
    await ctx.reload();
    const selector = confirmed ? "#c153ExchangeAccept" : "#c153ExchangeDecline";
    await ctx.page.locator(selector).waitFor({state: "visible"});
    const answered = await clickDecision(ctx, selector, {
      decision_id: before.decision.decision_id,
      confirmed,
    });
    assert.equal(answered.public.round, before.public.round, "must not auto-harvest");
    assert.equal(answered.harvest?.phase, "feeding");
    const preview = answered.harvest.preview;
    assert.deepEqual(preview.workers_placed, preview.work_quota, "actual final placement");
    assert.equal(preview.players[before.decision.actor_seat].house, before.decision.to_house);
    // No planted fields or card other than C153 can change these resources
    // in the field preview under the controlled action policy.
    assertOwnerAnswer(owner(before), preview.players[0], confirmed);
    const fed = await ctx.api("/api/harvest", {
      feeding: require("./support/verify-batch7.cjs").FEED,
    });
    assert.equal(fed.harvest?.phase, "breeding", "manual feeding must commit before breeding");
    const next = await finishHarvest(ctx.api, fed);
    assert.equal(next.public.round, before.public.round + 1);
    const saved = await ctx.api("/api/save", {});
    const loaded = await loadSaveText(ctx, saved.save_text);
    assert.deepEqual(loaded.public, next.public);
    assert.equal((await ctx.api("/api/save", {})).save_text, saved.save_text);
  }
  t.diagnostic(`timing: replay=${Date.now() - replayStart}ms`);
  assert.deepEqual(ctx.errors, []);
});
