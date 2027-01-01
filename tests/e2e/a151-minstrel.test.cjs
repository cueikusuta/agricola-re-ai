"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {openBrowser, client} = require("./optional-choice-helpers.cjs");

// Pool-held: A151 Minstrel is implemented in the engine (implementation_status
// "tested") but is intentionally excluded from every deal pool by the shared
// CardPool rules, not by a Web-specific defect.
// CardPool excludes cards whose effects include a dormant round-start handler (StartRoundCopyUnusedRoundSpace) via has_unwired_gameplay_effect in src/registry.rs.
// Without releasing that protection the card cannot be obtained or played in
// the browser, so no card-level Web pass is recorded (web_test_status stays
// not_run). This test pins the pool-held state across all printed player counts.
test("A151: Minstrel is held out of the Web implemented deal pool for 2/3/4 players", {
  timeout: 120000,
}, async t => {
  const {page} = await openBrowser(t);
  const ui = client(page);
  for (const players of [2, 3, 4]) {
    const view = await ui.api("/api/new", {players, seed: 1, budget: 1, preset: "implemented"});
    const ids = view.card_definitions.map(card => card.id);
    assert.ok(!ids.includes("A151"), `A151 stays held out of the ${players}-player implemented pool`);
  }
});


const {start, playOccupation, finishHarvest, loadSaveText, FEED} =
  require("./support/verify-batch7.cjs");

// Exact held registry definition from src/cards/presets.rs, supplied at
// game creation. The normal-deal assertion above remains unchanged.
const A151 = {
  id: "A151", kind: "occupation", cost: [], points: 0,
  effects: [
    {Prerequisite: {rule: {minimum_players: 4}}},
    {StartRoundCopyUnusedRoundSpace: {max_round: 4}},
    {ReturningHomeCopyEffect: {max_round: 4}},
  ],
};
const owner = view => view.public.players[0];
const amount = (p, good) => p.supply[good] ?? 0;
const roundSpaces = ["grain_utilization", "fencing", "sheep_market", "major_improvement"];
const roundSpaceName = id => id.replace(/([a-z])([A-Z])/g, "$1_$2").toLowerCase();

function offer(view) {
  const d = view.decision;
  if (d?.type !== "returning_home_decision" || d.op?.op !== "copy_round_space"
      || d.source_card !== "A151") return null;
  return d;
}
function purchase(view) {
  const d = offer(view);
  if (!d || view.public.round !== 4) return null;
  if (d.op.space === "major_improvement") {
    for (const [id, clay] of [["fireplace2", 2], ["fireplace3", 3]]) {
      if (view.public.improvement_market.includes(id)
          && amount(owner(view), "clay") >= clay) return {id, clay};
    }
  }
  if (d.op.space === "fencing" && owner(view).pastures.length === 0
      && amount(owner(view), "wood") >= 4) {
    const cell = owner(view).farm.findIndex(c => c.tile === "Empty" && !c.stable);
    if (cell >= 0) return {fenceCell: cell};
  }
  if (d.op.space === "sheep_market" && owner(view).pet == null
      && (view.public.animal_accumulations.sheep_market ?? 0) > 0) {
    return {sheep: view.public.animal_accumulations.sheep_market};
  }
  return null;
}
function selectAction(view, order) {
  const p = owner(view);
  const legal = view.legal;
  const emptyCell = p.farm.findIndex(c => c.tile === "Empty" && !c.stable);
  const field = p.farm.findIndex(c => c.tile?.Field && !c.tile.Field.crop);
  // The failing Hosted runs reached fencing offers but had no funded
  // candidate. Prioritize real wood before setup sow/clay; optionally take
  // starting player if the CPUs already emptied the wood piles.
  const wood = ["forest", "grove", "copse"].filter(id => legal.includes(id))
    .sort((a, b) => (view.public.accumulations[b] ?? 0) - (view.public.accumulations[a] ?? 0));
  if (amount(p, "wood") < 4 && wood.length
      && (order === 1 || p.played_cards.includes("A151"))) {
    return {space: wood[0], detail: "None"};
  }
  if (!p.played_cards.includes("A151")) {
    const space = ["lessons", "extra_lessons"].find(id => legal.includes(id));
    if (space) return {space, detail: {PlayOccupation: {card_id: "A151"}}};
  }
  if (view.public.round === 4) {
    if (legal.includes("grain_utilization") && field >= 0 && amount(p, "grain") > 0) {
      return {space: "grain_utilization", detail: {Sow: {
        plantings: [{cell: field, crop: "grain", extra: false}], bake: 0,
      }}};
    }
    const pile = view.public.animal_accumulations.sheep_market ?? 0;
    if (legal.includes("sheep_market") && owner(view).pet == null && pile > 0
        && order === 0) {
      return {space: "sheep_market", detail: {Animals: {
        animal: "sheep", to_pastures: [], to_stables: [],
        pet: true, discard: pile - 1, cook: 0, to_cards: [],
      }}};
    }
  } else {
    if (amount(p, "wood") < 4 && legal.includes("meeting_place")
        && view.public.start_player !== 0) {
      return {space: "meeting_place", detail: "None"};
    }
    if (legal.includes("farmland") && emptyCell >= 0 && field < 0) {
      return {space: "farmland", detail: {Plow: {cell: emptyCell}}};
    }
    if (legal.includes("grain_seeds") && amount(p, "grain") === 0) {
      return {space: "grain_seeds", detail: "None"};
    }
  }
  const spaces = [
    ...(amount(p, "clay") < 3 ? ["clay_pit", "hollow"] : []),
    ...(amount(p, "wood") < 4 ? ["forest", "copse", "grove"] : []),
    ...(order === 0 ? ["day_laborer", "fishing", "traveling_players"]
      : ["traveling_players", "fishing", "day_laborer"]),
    "grain_seeds", "forest", "copse", "grove", "clay_pit", "hollow", "reed_bank",
  ];
  const space = spaces.find(id => legal.includes(id));
  return space ? {space, detail: "None"} : null;
}

test("A151: real R4 unique unused space, rendered use/decline, manual harvest and canonical replay", {
  timeout: 300000,
}, async t => {
  const ctx = await start(t, {players: 4, cardIds: ["A151"], definitions: {A151}});
  const cardSet = ctx.deal.card_set;
  const trace = {dealt: 0, played: 0, r4Offers: {}, r4Details: [], r4HarvestWithoutOffer: 0, noAction: 0};
  async function reach(seed, order, deal, ui = false) {
    let view = await ctx.api("/api/new", {players: 4, seed, budget: 1, card_set: deal});
    if (!view.hand.includes("A151")) return null;
    trace.dealt++;
    let played = false;
    for (let step = 0; step < 32; step++) {
      if (!played && owner(view).played_cards.includes("A151")) {
        trace.played++;
        played = true;
      }
      if (view.public.round === 4 && offer(view)) {
        const space = offer(view).op.space;
        trace.r4Offers[space] = (trace.r4Offers[space] ?? 0) + 1;
        if (trace.r4Details.length < 25) trace.r4Details.push({
          seed, order, space, wood: amount(owner(view), "wood"),
          clay: amount(owner(view), "clay"), pastures: owner(view).pastures.length,
          empty: owner(view).farm.filter(c => c.tile === "Empty" && !c.stable).length,
        });
      }
      if (purchase(view)) return view;
      if (view.harvest && view.public.round === 4 && played) trace.r4HarvestWithoutOffer++;
      if (view.public.round > 4 || view.harvest || view.public.finished) return null;
      if (view.decision) {
        assert.ok(offer(view), "only the dealt A151 can have an active card decision");
        view = await ctx.api("/api/decision", {
          decision_id: view.decision.decision_id, returning_home_response: null,
        });
        continue;
      }
      const action = selectAction(view, order);
      if (!action) { trace.noAction++; return null; }
      if (ui && action.detail?.PlayOccupation?.card_id === "A151") {
        view = await playOccupation(ctx, "A151", action.space);
        assert.ok(owner(view).played_cards.includes("A151"));
      } else {
        view = await ctx.api("/api/play", action);
      }
    }
    return null;
  }
  let seed, order, foundSet;
  outer: for (let candidate = 1; candidate <= 128; candidate++) {
    // Use the same established controlled-deal technique as dealWithCards:
    // replace a dealt filler slot BEFORE creating the actual game. No
    // board, stock, hand, or log is edited after game creation.
    const initial = await ctx.api("/api/new", {players: 4, seed: candidate, budget: 1, card_set: cardSet});
    let deal = cardSet;
    if (!initial.hand.includes("A151")) {
      const slot = initial.hand.find(id => id.startsWith("E2E_occupation_"));
      const filler = cardSet.definitions.find(card => card.id === slot);
      const real = cardSet.definitions.find(card => card.id === "A151");
      assert.ok(filler && real);
      deal = {definitions: cardSet.definitions.map(card =>
        card.id === slot ? real : card.id === "A151" ? filler : card)};
    }
    for (const policy of [1, 0]) {
      if (await reach(candidate, policy, deal)) {
        seed = candidate; order = policy; foundSet = deal; break outer;
      }
    }
  }
  assert.ok(seed, `real legal seeded 4p game reaches a funded R4 A151 offer: ${JSON.stringify(trace)}`);
  const before = await reach(seed, order, foundSet, true);
  assert.ok(before);
  const d = offer(before);
  const chosen = purchase(before);
  assert.ok(chosen && d);
  assert.equal(d.player, 0);
  assert.equal(before.public.round, 4);
  assert.ok(owner(before).played_cards.includes("A151"));
  const unused = before.public.revealed.map(roundSpaceName)
    .filter(space => roundSpaces.includes(space) && !before.public.used.includes(space));
  assert.deepEqual(unused, [d.op.space], "exactly one of the actual four round-card spaces is unused");
  assert.deepEqual(d.options, [d.op.space]);
  assert.deepEqual(before.public.workers_placed, before.public.work_quota);
  t.diagnostic(`A151 seed=${seed}, R4 unique unused=${d.op.space}`);
  const paused = await ctx.api("/api/save", {});
  assert.equal(typeof paused.save_text, "string");

  for (const accept of [false, true]) {
    const restored = await loadSaveText(ctx, paused.save_text);
    assert.deepEqual(restored.public, before.public);
    assert.deepEqual(restored.decision, d);
    assert.equal((await ctx.api("/api/save", {})).save_text, paused.save_text);
    await ctx.reload();
    let posted;
    const actualPost = ctx.page.waitForRequest(req =>
      new URL(req.url()).pathname === "/api/decision" && req.method() === "POST");
    if (accept) {
      await ctx.page.locator("#actions button").filter({hasText: "複製スペースを使う"}).click();
      if (chosen.id) {
        await ctx.page.locator("#buyKind").selectOption("major");
        await ctx.page.locator("#buy").selectOption(chosen.id);
        await ctx.page.locator("#mode").selectOption("Pay");
      } else if (chosen.fenceCell !== undefined) {
        await ctx.page.locator("#pastures").fill(String(chosen.fenceCell));
      } else {
        await ctx.page.locator("#pet").check();
        await ctx.page.locator("#discard").fill(String(chosen.sheep - 1));
      }
      posted = await ctx.uiPost("/api/decision", () => ctx.page.locator("#confirm").click());
    } else {
      posted = await ctx.uiPost("/api/decision", () =>
        ctx.page.locator("#actions button").filter({hasText: "辞退する"}).click());
    }
    assert.equal(posted.ok, true, posted.text);
    const payload = (await actualPost).postDataJSON();
    assert.equal(payload.decision_id, d.decision_id);
    if (!accept) assert.equal(payload.returning_home_response, null);
    else if (chosen.id) {
      assert.equal(payload.returning_home_response?.BuyWithMode?.improvement, chosen.id);
      assert.equal(payload.returning_home_response?.BuyWithMode?.mode, "Pay");
    } else if (chosen.fenceCell !== undefined) {
      assert.deepEqual(payload.returning_home_response, {Fence: {pastures: [[chosen.fenceCell]]}});
    } else {
      assert.equal(payload.returning_home_response?.Animals?.pet, true);
      assert.equal(payload.returning_home_response?.Animals?.discard, chosen.sheep - 1);
    }
    const answered = posted.view;
    assert.equal(answered.public.round, 4, "A151 must not skip actual manual feeding");
    assert.equal(answered.harvest?.phase, "feeding");
    assert.deepEqual(answered.public.workers_placed, before.public.workers_placed);
    assert.deepEqual(answered.public.used, before.public.used);
    const preview = answered.harvest.preview.players[0];
    if (chosen.id) {
      assert.equal(preview.improvements.includes(chosen.id), accept);
      assert.equal(amount(preview, "clay"),
        amount(owner(before), "clay") - (accept ? chosen.clay : 0));
    } else if (chosen.fenceCell !== undefined) {
      assert.equal(preview.pastures.length, accept ? 1 : 0);
      if (accept) assert.deepEqual(preview.pastures[0].cells, [chosen.fenceCell]);
      assert.equal(amount(preview, "wood"),
        amount(owner(before), "wood") - (accept ? 4 : 0));
    } else {
      assert.equal(preview.pet ?? null, accept ? "sheep" : null);
    }
    const fed = await ctx.api("/api/harvest", {feeding: FEED});
    assert.equal(fed.harvest?.phase, "breeding");
    const next = await finishHarvest(ctx.api, fed);
    assert.equal(next.public.round, 5);
    const saved = await ctx.api("/api/save", {});
    const loaded = await loadSaveText(ctx, saved.save_text);
    assert.deepEqual(loaded.public, next.public);
    assert.equal((await ctx.api("/api/save", {})).save_text, saved.save_text);
  }
  assert.deepEqual(ctx.errors, []);
});
