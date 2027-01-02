"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  animalCount, finishHarvest, loadSaveText, playOccupation, saveReload, start,
} = require("./support/verify-batch7.cjs");
const {BASE} = require("./support/web-card-batch.cjs");

// Canonical A158 definition for a controlled supplemental 4-player test deal.
// The normal implemented pool still holds A158 out (pinned across 2/3/4 players
// by tests/e2e/a158-culinary-artist.test.cjs). C152 and A099 are pulled from
// the real 4-player implemented pool; no supply, played-card, pending or hash
// injection is used anywhere in this file.
const A158 = {
  id: "A158",
  kind: "occupation",
  cost: [],
  points: 0,
  effects: [{OtherPlayerInterruptCard: {kind: "a158_kitchen_artist"}}],
};

const HARVEST_ROUNDS = new Set([4, 7, 9, 11, 13, 14]);
const ALL_A158_CHOICES = ["wheat", "sheep", "vegetable"];
// Every space in this list accepts Detail::None legally (unlike "farmland",
// which requires a plow site detail).
const DETAIL_FREE_SPACES = [
  "forest", "clay_pit", "reed_bank", "hollow", "resource_market",
  "copse", "grove", "vegetable_seeds", "western_quarry", "eastern_quarry",
  "meeting_place", "grain_seeds",
];
const HARVEST_DRAIN_ORDER = [
  "fishing", "day_laborer", "forest", "clay_pit", "reed_bank", "hollow",
  "resource_market", "copse", "grove", "vegetable_seeds", "western_quarry",
  "eastern_quarry", "meeting_place", "grain_seeds",
];

async function postRaw(page, route, data) {
  const response = await page.request.post(new URL(route, BASE).href, {data});
  return {ok: response.ok(), status: response.status(), text: await response.text()};
}

async function clickDecision(page, selector) {
  const [response] = await Promise.all([
    page.waitForResponse(r =>
      new URL(r.url()).pathname === "/api/decision" && r.request().method() === "POST"),
    page.locator(selector).click(),
  ]);
  const text = await response.text();
  assert.equal(response.ok(), true, `${selector} -> /api/decision failed: ${text}`);
  return JSON.parse(text);
}

async function declineDecisionApi(api, decision) {
  if (decision.type === "c152_puppeteer_interrupt") {
    return api("/api/decision", {decision_id: decision.decision_id, choice_index: null});
  }
  if (decision.type === "a158_culinary_artist") {
    return api("/api/decision", {decision_id: decision.decision_id, a158_choice: null});
  }
  throw new Error(`unexpected decision ${decision.type}: ${JSON.stringify(decision)}`);
}

async function playSafeStep(api, view, {keepGrain = 2, keepFood = 2, allowTraveling = false} = {}) {
  const me = view.public.players[0];
  let space = null;
  if (me.supply.grain < keepGrain && view.legal.includes("grain_seeds")) {
    space = "grain_seeds";
  } else if (me.supply.food < keepFood && view.legal.includes("day_laborer")) {
    space = "day_laborer";
  } else if (allowTraveling && view.legal.includes("traveling_players")) {
    space = "traveling_players";
  } else {
    space = DETAIL_FREE_SPACES.find(id => view.legal.includes(id))
      ?? (view.legal.includes("fishing") ? "fishing" : null)
      ?? (view.legal.includes("day_laborer") ? "day_laborer" : null);
  }
  assert.ok(space, `no detail-free legal action at round ${view.public.round}: ${view.legal.join(",")}`);
  return api("/api/play", {space, detail: "None"});
}

async function setupPlayed(ctx, view, cardId, {needFood = 0} = {}) {
  let current = view;
  for (let step = 0; step < 600; step++) {
    if (current.decision) {
      current = await declineDecisionApi(ctx.api, current.decision);
      continue;
    }
    if (current.harvest) {
      current = await finishHarvest(ctx.api, current);
      continue;
    }
    assert.equal(current.public.finished, false, `game finished before playing ${cardId}`);
    if (current.public.players[0].played_cards.includes(cardId)) return current;
    const me = current.public.players[0];
    if (me.supply.food >= needFood) {
      const lesson = ["lessons", "extra_lessons"].find(id => current.legal.includes(id));
      if (lesson && current.hand.includes(cardId)) {
        current = await playOccupation(ctx, cardId, lesson);
        continue;
      }
    }
    current = await playSafeStep(ctx.api, current, {keepGrain: 0, keepFood: Math.max(needFood, 1)});
  }
  throw new Error(`could not play ${cardId}`);
}

async function assertInvalidA158Payloads(page, decision) {
  const id = decision.decision_id;
  const offered = new Set(decision.options.map(option => option.choice));
  const invalid = [
    {decision_id: id + 1, a158_choice: decision.options[0].choice},
    {decision_id: id, a158_choice: "grain"},
    {decision_id: id, a158_choice: "wheat,vegetable"},
    {decision_id: id, a158_choice: ""},
    {decision_id: id, a158_choice: 4},
    {decision_id: id, cancel: true},
  ];
  for (const key of ALL_A158_CHOICES) {
    if (!offered.has(key)) {
      invalid.push({decision_id: id, a158_choice: key});
    }
  }
  for (const payload of invalid) {
    const res = await postRaw(page, "/api/decision", payload);
    assert.equal(res.ok, false, `invalid A158 payload must be rejected: ${JSON.stringify(payload)}`);
  }
}

test("A158: Culinary Artist follows C152 on rival Traveling Players, renders real Web buttons, rejects invalid payloads, declines/accepts wheat, and survives save/reload", {
  timeout: 240000,
}, async t => {
  const ctx = await start(t, {
    players: 4,
    cardIds: ["A158", "C152", "A099"],
    definitions: {A158},
  });
  const {api, errors, page} = ctx;
  assert.ok(ctx.view.card_definitions.some(card => card.id === "C152"), "C152 comes from the real 4p pool");
  assert.ok(ctx.view.card_definitions.some(card => card.id === "A099"), "A099 comes from the real 4p pool");
  assert.ok(ctx.view.card_definitions.some(card => card.id === "A158"), "A158 supplied in controlled deal");

  // Play C152 (0 fee), gain food for the 2nd occupation fee + C152 payment,
  // play A158 (1 food fee), and keep A099 in hand as the C152-playable occ.
  let view = await setupPlayed(ctx, ctx.view, "C152", {needFood: 0});
  view = await setupPlayed(ctx, view, "A158", {needFood: 2});
  assert.ok(view.public.players[0].played_cards.includes("C152"));
  assert.ok(view.public.players[0].played_cards.includes("A158"));
  assert.ok(view.hand.includes("A099"), "A099 remains playable in hand for C152");

  // Gather at least 2 grain and 2 food, then wait for a non-final-worker rival
  // Traveling Players turn where both C152 and A158 are affordable.
  let c152Save = null;
  let c152View = null;
  for (let step = 0; step < 600; step++) {
    if (view.decision) {
      const me = view.public.players[0];
      if (
        view.decision.type === "c152_puppeteer_interrupt"
        && me.supply.food >= 1
        && me.supply.grain >= 1
        && view.decision.options.some(option => option.card_id === "A099")
      ) {
        const saved = await postRaw(page, "/api/save", {});
        if (saved.ok) {
          c152Save = JSON.parse(saved.text);
          c152View = view;
          break;
        }
      }
      view = await declineDecisionApi(api, view.decision);
      continue;
    }
    if (view.harvest) {
      view = await finishHarvest(api, view);
      continue;
    }
    assert.equal(view.public.finished, false, "game finished before a non-final C152 -> A158 offer");
    view = await playSafeStep(api, view, {keepGrain: 3, keepFood: 3});
  }
  assert.ok(c152Save && c152View, "reached a savable rival Traveling Players C152 -> A158 offer");

  const c152Decision = c152View.decision;
  const actor = c152Decision.actor;
  assert.notEqual(actor, 0, "C152 triggers on another seat's Traveling Players use");
  assert.equal(c152Decision.cost_food, 1);
  const a099Index = c152Decision.options.findIndex(option => option.card_id === "A099");
  assert.ok(a099Index >= 0, "C152 offers A099 from hand");

  const preC152Food = c152View.public.players[0].supply.food;
  const preC152Grain = c152View.public.players[0].supply.grain;
  const preC152ActorFood = c152View.public.players[actor].supply.food;

  // Verify C152 renders in Chromium, then Branch A: decline C152 -> A158 opens.
  await ctx.reload();
  assert.equal(await page.locator("#c152Decline").count(), 1, "C152 decline button is rendered");
  assert.equal(await page.locator(`#c152Choice_${a099Index}`).count(), 1, "C152 A099 button is rendered");
  const a158AfterDeclineC152 = await clickDecision(page, "#c152Decline");
  const a158Decision = a158AfterDeclineC152.decision;
  assert.ok(a158Decision, "A158 must open immediately after declining C152");
  assert.equal(a158Decision.type, "a158_culinary_artist");
  assert.equal(a158Decision.source_card, "A158");
  assert.equal(a158Decision.player, 0);
  assert.equal(a158Decision.actor, actor);
  assert.equal(a158Decision.space, "traveling_players");
  const wheatOption = a158Decision.options.find(option => option.choice === "wheat");
  assert.deepEqual(wheatOption, {
    choice: "wheat",
    give: "grain",
    good: "wheat",
    give_amount: 1,
    food: 4,
  });
  const ownerBefore = a158AfterDeclineC152.public.players[0];
  assert.equal(ownerBefore.supply.food, preC152Food, "declining C152 spends no food");
  assert.equal(ownerBefore.supply.grain, preC152Grain);
  assert.equal(
    a158AfterDeclineC152.public.players[actor].supply.food,
    preC152ActorFood,
    "declining C152 leaves the rival's Traveling Players food untouched",
  );
  assert.equal(
    a158Decision.options.some(option => option.choice === "sheep"),
    animalCount(ownerBefore, "sheep") >= 1,
    "sheep option matches real farm stock",
  );
  assert.equal(
    a158Decision.options.some(option => option.choice === "vegetable"),
    ownerBefore.supply.vegetable >= 1,
    "vegetable option matches real supply",
  );

  // Save -> reload -> verify rendered A158 Web buttons and notice.
  const a158Save = await api("/api/save", {});
  await ctx.reload();
  assert.equal(await page.locator("#a158_wheat").count(), 1, "A158 wheat button is rendered");
  assert.equal(await page.locator("#a158Decline").count(), 1, "A158 decline button is rendered");
  assert.match(await page.locator("#notice").textContent(), /台所の芸術家/);

  // Reject stale/unknown/unoffered/cancel payloads atomically.
  await assertInvalidA158Payloads(page, a158Decision);

  // Decline through the rendered Web button: zero grain/food deltas.
  const declined = await clickDecision(page, "#a158Decline");
  assert.equal(declined.public.players[0].supply.grain, preC152Grain);
  assert.equal(declined.public.players[0].supply.food, preC152Food);

  // Restore exact live A158 offer and accept wheat -> 4 food through Chromium.
  await loadSaveText(ctx, a158Save.save_text);
  assert.equal(await page.locator("#a158_wheat").count(), 1);
  const accepted = await clickDecision(page, "#a158_wheat");
  assert.equal(accepted.public.players[0].supply.grain, preC152Grain - 1, "owner pays 1 grain");
  assert.equal(accepted.public.players[0].supply.food, preC152Food + 4, "owner gains 4 food");
  if (!accepted.harvest) {
    await saveReload(ctx, loaded => {
      assert.equal(loaded.public.players[0].supply.grain, preC152Grain - 1);
      assert.equal(loaded.public.players[0].supply.food, preC152Food + 4);
    });
  }

  // Branch B: restore C152 offer, ACCEPT C152 to play A099 for free (1 food to
  // rival), and confirm A158 STILL opens afterwards with tail eligibility intact.
  await loadSaveText(ctx, c152Save.save_text);
  const a158AfterAcceptC152 = await clickDecision(page, `#c152Choice_${a099Index}`);
  assert.equal(a158AfterAcceptC152.decision?.type, "a158_culinary_artist",
    "A158 must still open after accepting C152");
  assert.equal(a158AfterAcceptC152.decision.actor, actor);
  assert.ok(a158AfterAcceptC152.public.players[0].played_cards.includes("A099"),
    "C152 played A099 for free");
  assert.equal(a158AfterAcceptC152.public.players[0].supply.food, preC152Food - 1,
    "C152 paid 1 food to the rival");
  assert.equal(a158AfterAcceptC152.public.players[actor].supply.food, preC152ActorFood + 1,
    "rival received 1 food from C152 independently of Traveling Players");
  await ctx.reload();
  const acceptedBoth = await clickDecision(page, "#a158_wheat");
  assert.equal(acceptedBoth.public.players[0].supply.grain, preC152Grain - 1);
  assert.equal(acceptedBoth.public.players[0].supply.food, preC152Food + 3,
    "net owner food is -1 (C152) + 4 (A158 wheat)");
  assert.ok(acceptedBoth.public.players[0].played_cards.includes("A099"));
  if (!acceptedBoth.harvest) {
    await saveReload(ctx, loaded => {
      assert.equal(loaded.public.players[0].supply.grain, preC152Grain - 1);
      assert.equal(loaded.public.players[0].supply.food, preC152Food + 3);
      assert.ok(loaded.public.players[0].played_cards.includes("A099"));
    });
  }

  // Negative check: from the live post-Branch-B state, drive until the human's
  // own Traveling Players use is legal with grain >= 1 and confirm neither
  // A158 nor C152 triggers.
  let neg = acceptedBoth;
  let sawOwnTheater = false;
  for (let step = 0; step < 300; step++) {
    if (neg.decision) {
      neg = await declineDecisionApi(api, neg.decision);
      continue;
    }
    if (neg.harvest) {
      neg = await finishHarvest(api, neg);
      continue;
    }
    if (neg.public.finished) break;
    const me = neg.public.players[0];
    if (me.supply.grain >= 1 && me.supply.food >= 1 && neg.legal.includes("traveling_players")) {
      const played = await api("/api/play", {space: "traveling_players", detail: "None"});
      assert.equal(played.decision, null, "owner's own Traveling Players use must not trigger A158 or C152");
      sawOwnTheater = true;
      break;
    }
    neg = await playSafeStep(api, neg, {keepGrain: 2, keepFood: 2});
  }
  assert.ok(sawOwnTheater, "exercised owner's own Traveling Players negative legally");

  t.diagnostic(`verified on seed=${ctx.seed}, actor=${actor}, round=${c152View.public.round}`);
  assert.deepEqual(errors, []);
});

test("A158: final-worker rival Traveling Players preserves owner exchange ahead of manual harvest feeding and survives next-round save/reload", {
  timeout: 240000,
}, async t => {
  const ctx = await start(t, {
    players: 4,
    cardIds: ["A158"],
    definitions: {A158},
  });
  const {api, errors, page, deal} = ctx;

  let hit = null;
  let games = 0;
  let a158Offers = 0;
  let harvestOffers = 0;
  let saveBlocked = 0;
  // Use the same legal 4-player card_set across deterministic seeds until a
  // rival CPU takes Traveling Players as the final worker of a harvest round
  // while A158 is in play and the owner legally holds grain.
  // Note: A158 lands in seat 0's hand on ~1/4 of random seeds, so bound by
  // actual dealt games (120) rather than raw seed count.
  // Seed 236 is the known good deal under the per-seed modes below; the full
  // 600-seed scan stays as the fallback.
  const seedOrder = [...new Set([236, ...Array.from({length: 600}, (_, i) => deal.seed + i)])];
  let scannedSeeds = 0;
  const scanStart = Date.now();
  for (const seed of seedOrder) {
    if (games >= 120 || hit) break;
    scannedSeeds++;
    let view = seed === deal.seed
      ? ctx.view
      : await api("/api/new", {players: 4, seed, budget: 1, card_set: deal.card_set});
    if (!view.hand.includes("A158")) continue;
    games++;
    // The reset/drain policy is tied to the seed, not its scan position, so
    // the seeded order above does not change any game.
    const resetMode = seed % 3; // 0: R-1 reset (1 food), 1: R-2 reset (2 food), 2: untouched
    const drainOrder = seed % 2 === 0
      ? ["day_laborer", "fishing", ...HARVEST_DRAIN_ORDER.slice(2)]
      : HARVEST_DRAIN_ORDER;

    for (let step = 0; step < 300; step++) {
      if (view.decision) {
        if (view.decision.type === "a158_culinary_artist") {
          a158Offers++;
          if (HARVEST_ROUNDS.has(view.public.round)) harvestOffers++;
          const saveTry = await postRaw(page, "/api/save", {});
          if (!saveTry.ok) {
            saveBlocked++;
            if (
              HARVEST_ROUNDS.has(view.public.round)
              && view.decision.options.some(option => option.choice === "wheat")
            ) {
              hit = {seed, view, saveError: saveTry.text};
              break;
            }
          }
        }
        view = await declineDecisionApi(api, view.decision);
        continue;
      }
      if (view.harvest) {
        view = await finishHarvest(api, view);
        continue;
      }
      if (view.public.finished) break;

      const me = view.public.players[0];
      if (!me.played_cards.includes("A158")) {
        const lesson = ["lessons", "extra_lessons"].find(id => view.legal.includes(id));
        if (lesson) {
          view = await api("/api/play", {
            space: lesson,
            detail: {PlayOccupation: {card_id: "A158"}},
          });
          continue;
        }
      }
      // During harvest rounds, keep food high enough not to burn grain and
      // drain competing high-value spaces so rivals are more likely to take
      // Traveling Players on the final worker. On half of the games, reset
      // Traveling Players in the round before a harvest as well.
      if (HARVEST_ROUNDS.has(view.public.round)) {
        const preferred = (me.supply.grain < 2 && view.legal.includes("grain_seeds"))
          ? "grain_seeds"
          : (me.supply.food < 5
            ? ["fishing", "day_laborer"].find(id => view.legal.includes(id))
            : null)
            ?? drainOrder.find(id => view.legal.includes(id));
        assert.ok(preferred, `no detail-free legal action at harvest round ${view.public.round}: ${view.legal.join(",")}`);
        view = await api("/api/play", {space: preferred, detail: "None"});
        continue;
      }
      const allowTraveling = (resetMode === 0 && HARVEST_ROUNDS.has(view.public.round + 1))
        || (resetMode === 1 && HARVEST_ROUNDS.has(view.public.round + 2));
      view = await playSafeStep(api, view, {
        keepGrain: 2,
        keepFood: 3,
        allowTraveling,
      });
    }
  }
  assert.ok(
    hit,
    `reached a legal final-worker rival Traveling Players A158 offer before harvest `
    + `(games=${games}, a158Offers=${a158Offers}, harvestOffers=${harvestOffers}, saveBlocked=${saveBlocked})`,
  );

  t.diagnostic(`A158 effect scan: dealSeed=${deal.seed} hitSeed=${hit.seed} scannedSeeds=${scannedSeeds} games=${games} elapsedMs=${Date.now() - scanStart}`);
  const {seed, view, saveError} = hit;
  const decision = view.decision;
  const harvestRound = view.public.round;
  const actor = decision.actor;
  assert.equal(view.harvest, null, "harvest must wait until the staged A158 choice resolves");
  assert.equal(decision.type, "a158_culinary_artist");
  assert.equal(decision.source_card, "A158");
  assert.equal(decision.player, 0);
  assert.notEqual(actor, 0);
  assert.equal(decision.space, "traveling_players");
  assert.match(saveError, /選択と収穫を確定/, "live PostWorkSequence save is blocked until settled");

  // Cancelling a rival's final-worker trigger must be refused without clearing it.
  const cancelRes = await postRaw(page, "/api/decision", {
    decision_id: decision.decision_id,
    cancel: true,
  });
  assert.equal(cancelRes.ok, false, "cancel must be refused on rival's staged A158 offer");
  assert.match(cancelRes.text, /相手の手を取り消せません/);

  // Real Chromium renders the staged final-worker A158 buttons and notice.
  await ctx.reload();
  assert.equal(await page.locator("#a158_wheat").count(), 1, "staged A158 wheat button is rendered");
  assert.equal(await page.locator("#a158Decline").count(), 1, "staged A158 decline button is rendered");
  assert.match(await page.locator("#notice").textContent(), /台所の芸術家/);

  const grainBefore = view.public.players[0].supply.grain;
  const foodBefore = view.public.players[0].supply.food;
  const actorFoodBefore = view.public.players[actor].supply.food;

  // Accepting wheat settles +4 food / -1 grain right into manual feeding preview.
  const afterAccept = await clickDecision(page, "#a158_wheat");
  assert.equal(afterAccept.decision, null);
  assert.equal(afterAccept.harvest?.phase, "feeding", "A158 choice transitions into manual feeding");
  const previewOwner = afterAccept.harvest.preview.players[0];
  assert.equal(previewOwner.supply.grain, grainBefore - 1, "wheat deducted before feeding");
  assert.equal(previewOwner.supply.food, foodBefore + 4, "4 food added before feeding");
  assert.ok(
    afterAccept.harvest.preview.players[actor].supply.food >= actorFoodBefore + 1,
    "rival collected Traveling Players food independently before feeding",
  );

  const owed = 2 * (previewOwner.family - previewOwner.newborns) + previewOwner.newborns;
  const afterHarvest = await finishHarvest(api, afterAccept);
  assert.equal(afterHarvest.public.round, harvestRound + 1, "harvest completed into next round");
  if (foodBefore + 4 >= owed) {
    assert.equal(afterHarvest.public.players[0].supply.grain, grainBefore - 1);
    assert.equal(afterHarvest.public.players[0].supply.food, foodBefore + 4 - owed);
  }
  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.round, harvestRound + 1);
    assert.equal(loaded.public.players[0].supply.grain, afterHarvest.public.players[0].supply.grain);
    assert.equal(loaded.public.players[0].supply.food, afterHarvest.public.players[0].supply.food);
  });

  t.diagnostic(`final-worker A158 verified on seed=${seed}, round=${harvestRound}, actor=${actor}, owed=${owed}, games=${games}, a158Offers=${a158Offers}`);
  assert.deepEqual(errors, []);
});
