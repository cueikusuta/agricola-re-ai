"use strict";

// D054 マスの池 (Trout Pool) external verification.
//
// Spec: data/bga-card-specs/D054.json — minor improvement, cost clay:2,
// 1 printed point. At the start of each work phase, if the Fishing
// accumulation holds at least 3 food, gain 1 food from the general supply.
// The food is never taken from the Fishing pile itself.
//
// Route: a normal 2-player Web deal (real D054 definition from the
// registry) -> the owner plays the setup occupation and then D054 through
// the rendered UI (Lessons / Meeting Place editors) -> ordinary rounds are
// driven with food-neutral placements while Fishing is left standing.
// Every returned view is checked: the owner's food delta of each step must
// equal the played action's own food effect, plus exactly the D054 gain
// (1 when the post-refill Fishing pile at the round start is >= 3, else 0).
// The dispatch pile is reconstructed independently of the gain: canonical
// work events determine whether Fishing was taken before round end, or the
// genuine final-work harvest preview gives the completed round's pile.
// The next-round refill is exactly one; the next used-space view determines
// whether CPU has subsequently taken it. Harvest food is checked at the
// feeding preview, breeding preview and actual commit.
// Required coverage: <=2 -> 0, exactly 3 -> 1, >=4 -> 1, actual owner
// Fishing take -> 0/next refill 1 -> no D054 food, and a harvest commit.
// The only non-owner evidence available on the Web route is that seat 1
// never holds D054; owner-only attribution at dispatch level is pinned by
// tests/d054_trout_pond.rs.
//
// The CPU may take Fishing while the pile stands at 2-3, which resets the
// accumulation; reaching a 3+ round-start pile is then a matter of the
// deal. An attempt that ends without full coverage is retried with the
// next seed (fresh legal deal, same card set). Delta mismatches are real
// failures and are never retried.

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation} = require("./support/verify.cjs");
const {playMinor, playOccupation, loadSaveText, start} = require("./support/verify-batch2.cjs");

const FEEDING = {
  priorities: [
    "stored_food", "joinery", "pottery", "basketry", "vegetables",
    "grain", "sheep", "boar", "cattle",
  ],
  preserve_pairs_first: true,
  extra_crafting: [],
};

// Food-neutral placements used to let rounds pass while the Fishing pile
// stands. Day Laborer (+2 food) is a last resort and is accounted for.
const NEUTRAL_SPACES = [
  "grain_seeds", "clay_pit", "reed_bank", "forest", "western_quarry",
  "eastern_quarry", "copse", "grove", "hollow", "resource_market",
];

const owner = view => view.public.players[0];
const pilePublic = publicState => publicState.accumulations?.fishing ?? 0;
const pile = view => pilePublic(view.public);
const sum = values => values.reduce((a,b)=>a+b,0);

function neutralAction(view) {
  // Keep a food buffer for harvest feeding; Day Laborer pays 2 food and
  // is accounted for in the step delta.
  if (owner(view).supply.food < 6 && view.legal.includes("day_laborer")) {
    return {space: "day_laborer", detail: "None", food: 2};
  }
  const space = NEUTRAL_SPACES.find(id => view.legal.includes(id));
  if (space) return {space, detail: "None", food: 0};
  if (view.legal.includes("farmland")) {
    const cell = owner(view).farm.findIndex(entry => entry.tile === "Empty");
    if (cell >= 0) return {space: "farmland", detail: {Plow: {cell}}, food: 0};
  }
  if (view.legal.includes("day_laborer")) return {space: "day_laborer", detail: "None", food: 2};
  return null;
}

class CoverageIncomplete extends Error {}

test("D054: Trout Pool pays 1 food at round start only when Fishing holds 3+ (Web UI route)", {
  timeout: 600000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_D054", {clay: 4, food: 30});
  const ctx = await start(t, {
    cardIds: ["D054", "E2E_SETUP_D054"],
    definitions: {E2E_SETUP_D054: setup},
  });
  const {api, errors} = ctx;

  // The human must be the start player so the Fishing pile visible in the
  // first human view of a round is the pile the round-start dispatch saw
  // (no CPU placement can precede it). Re-deal with the same card set
  // until that holds; both real cards must be in the human hand.
  async function dealFrom(seed) {
    let view = null;
    for (let s = seed; s < seed + 96; s++) {
      view = await api("/api/new", {
        players: 2, seed: s, budget: 1, card_set: ctx.deal.card_set,
      });
      await ctx.reload();
      if (view.public.start_player === 0 && view.hand.includes("D054") &&
          view.hand.includes("E2E_SETUP_D054")) {
        return {view, seed: s};
      }
    }
    throw new Error("no seed deals D054+setup to the start player hand");
  }

  const first = await dealFrom(ctx.seed);
  let view = first.view;
  let seed = first.seed;
  assert.equal(view.public.start_player, 0, "the owner starts round 1");
  assert.ok(view.hand.includes("D054"), "D054 is dealt to the human hand");
  const definition = (view.card_definitions ?? []).find(card => card.id === "D054");
  if (definition) {
    assert.equal(definition.kind, "minor_improvement");
    const costJson = JSON.stringify(definition.cost).toLowerCase();
    assert.ok(costJson.includes("clay") && costJson.includes("2"),
      `D054 printed cost is 2 clay (got ${costJson})`);
    assert.equal(definition.points, 1);
  }

  async function runAttempt() {
    const state = {
      d054Played: false,
      tookFishing: false,
      takeRound: null,
      harvestChecked: false,
      belowThreshold: false,
      exactThree: false,
      atLeastFour: false,
      postTakeBelow: false,
      transitions: [],
    };
    const covered = () => state.belowThreshold && state.exactThree &&
      state.atLeastFour && state.postTakeBelow && state.tookFishing && state.harvestChecked;

    async function workOffset() {
      const raw = (await api("/api/save", {})).save_text;
      return JSON.parse(raw).game.log.events.length;
    }

    function checkRound(prevRound, next, endPile, foodBefore, expectedActionFood) {
      assert.equal(next.public.round, prevRound + 1, "one ordinary round advance");
      const dispatch = endPile + 1;
      const gain = state.d054Played && dispatch >= 3 ? 1 : 0;
      assert.equal(owner(next).supply.food, foodBefore + expectedActionFood + gain,
        `round ${next.public.round}, independent dispatch pile ${dispatch}: D054 gain ${gain}`);
      // The new-round board's actual use status is independent of owner food.
      assert.equal(pile(next), next.public.used.includes("fishing") ? 0 : dispatch,
        "D054 itself never consumes the Fishing accumulation");
      if (!state.d054Played) return;
      state.transitions.push(`R${next.public.round}: dispatch=${dispatch}, gain=${gain}`);
      if (dispatch <= 2) state.belowThreshold = true;
      if (dispatch === 3) state.exactThree = true;
      if (dispatch >= 4) state.atLeastFour = true;
      if (state.takeRound === prevRound) {
        assert.equal(dispatch, 1, "next dispatch after the actual owner's Fishing take");
        assert.equal(gain, 0);
        state.postTakeBelow = true;
      }
    }

    async function checkStep(prev, next, actionFood, offset, actionSpace) {
      if (next.harvest?.phase === "feeding") {
        const projected = next.harvest.preview;
        assert.equal(projected.round, prev.public.round);
        assert.equal(projected.players[0].supply.food, owner(prev).supply.food + actionFood,
          "final work is visible in the feeding preview without a round-start reward");
        if (actionSpace === "fishing") assert.equal(pilePublic(projected), 0);
        return next;
      }
      if (next.public.round !== prev.public.round) {
        const raw = (await api("/api/save", {})).save_text;
        const works = JSON.parse(raw).game.log.events.slice(offset)
          .filter(event => event.kind === "work")
          .map(event => ({player: event.player, space: event.payload.Work.action.space}));
        const remaining = sum(prev.public.work_quota) - sum(prev.public.workers_placed);
        assert.ok(remaining > 0 && works.length >= remaining, "canonical final placements recorded");
        assert.deepEqual(works[0], {player: 0, space: actionSpace});
        const finalWorks = works.slice(0, remaining);
        const takenBeforeRefill = finalWorks.some(event => event.space === "fishing");
        const endPile = takenBeforeRefill ? 0 : pile(prev);
        checkRound(prev.public.round, next, endPile, owner(prev).supply.food, actionFood);
      } else {
        assert.equal(owner(next).supply.food, owner(prev).supply.food + actionFood,
          "no mid-round card reward");
        assert.ok(pile(next) <= pile(prev), "only a genuine take can reduce the mid-round pile");
        if (actionSpace === "fishing") assert.equal(pile(next), 0);
      }
      return next;
    }

    async function stepPlay(prev, action) {
      assert.equal(prev.decision, null, `unexpected decision ${prev.decision?.type}`);
      const offset = await workOffset();
      const next = await api("/api/play", {space: action.space, detail: action.detail});
      return checkStep(prev, next, action.food, offset, action.space);
    }

    async function stepHarvest(prev) {
      if (prev.harvest.phase === "feeding") {
        const before = prev.harvest.preview.players[0];
        assert.equal(before.family, 2, "the legal fixture keeps two adult workers");
        assert.ok(before.supply.food >= 4, "stored food covers feeding without conversions");
        const next = await api("/api/harvest", {feeding: FEEDING});
        assert.equal(next.harvest?.phase, "breeding");
        assert.equal(owner(next).supply.food, owner(prev).supply.food,
          "feeding submission stages but does not commit the underlying state");
        assert.equal(next.harvest.preview.players[0].supply.food, before.supply.food - 4,
          "exactly two adults' four food are charged in the breeding preview");
        assert.equal(pilePublic(next.harvest.preview), pilePublic(prev.harvest.preview),
          "feeding does not change the Fishing accumulation");
        return next;
      }
      assert.equal(prev.harvest.phase, "breeding");
      const projected = prev.harvest.preview;
      const next = await api("/api/harvest", {breeding: {births: []}});
      if (!next.public.finished) {
        checkRound(prev.public.round, next, pilePublic(projected),
          projected.players[0].supply.food, 0);
        if (state.d054Played) state.harvestChecked = true;
      } else {
        assert.equal(owner(next).supply.food, projected.players[0].supply.food);
      }
      return next;
    }

    // Phase 1: play the setup occupation (clay 4, food 30 on play) via the
    // Lessons UI so the owner can afford D054 and every harvest feeding.
    let setupPlayed = false;
    for (let guard = 0; guard < 200 && !setupPlayed; guard++) {
      if (view.harvest) { view = await stepHarvest(view); continue; }
      assert.equal(view.decision, null, `unexpected decision ${view.decision?.type}`);
      if (view.legal.includes("lessons")) {
        view = await playOccupation(ctx, "E2E_SETUP_D054");
        assert.ok(owner(view).played_cards.includes("E2E_SETUP_D054"));
        setupPlayed = true;
        break;
      }
      const action = neutralAction(view);
      assert.ok(action, `no neutral action at round ${view.public.round}`);
      view = await stepPlay(view, action);
    }
    assert.ok(setupPlayed, "setup occupation was played");

    // Phase 2: play D054 itself through the Meeting Place UI (clay 2). The
    // play may be the round's last action; D054 already counts for the
    // round start that follows it.
    assert.ok(owner(view).supply.clay >= 2, "the owner can afford D054 after the setup occupation");
    for (let guard = 0; guard < 200 && !state.d054Played; guard++) {
      if (view.harvest) { view = await stepHarvest(view); continue; }
      assert.equal(view.decision, null, `unexpected decision ${view.decision?.type}`);
      if (view.legal.includes("meeting_place")) {
        const prev = view;
        const offset = await workOffset();
        view = await playMinor(ctx, "D054");
        assert.ok(owner(view).played_cards.includes("D054"), "D054 enters the played area");
        assert.equal(owner(prev).supply.clay - owner(view).supply.clay, 2, "D054 costs 2 clay");
        state.d054Played = true;
        await checkStep(prev, view, 0, offset, "meeting_place");
        break;
      }
      const action = neutralAction(view);
      assert.ok(action, `no neutral action at round ${view.public.round}`);
      view = await stepPlay(view, action);
    }
    assert.ok(state.d054Played, "D054 was played through the UI");

    // Phase 3: leave Fishing standing until both the exactly-3 and the
    // 4-or-more round-start gains have been observed. Only then does the
    // owner take Fishing once (paying exactly the pile, no card bonus);
    // the following round start must then gain nothing. The CPU taking
    // Fishing in between only resets the pile; the loop keeps leaving it
    // standing until coverage completes or the game ends. CPU-first starts
    // are checked against actual work events and new-round used spaces.
    for (let guard = 0; guard < 800 && !covered(); guard++) {
      if (view.harvest) { view = await stepHarvest(view); continue; }
      if (view.public.finished) break;
      assert.equal(view.decision, null, `unexpected decision ${view.decision?.type}`);
      if (!state.tookFishing && state.exactThree && state.atLeastFour &&
          view.legal.includes("fishing") && pile(view) >= 3) {
        const take = pile(view);
        state.tookFishing = true;
        state.takeRound = view.public.round;
        const prev = view;
        const offset = await workOffset();
        await ctx.reload(); await ctx.openSpace("fishing");
        const result = await ctx.uiPost("/api/play", () => ctx.page.locator("#confirm").click());
        assert.equal(result.ok, true, result.text);
        view = await checkStep(prev, result.view, take, offset, "fishing");
        assert.ok((view.harvest ? pilePublic(view.harvest.preview) : pile(view)) <= 1,
          `taking Fishing empties the pile (now ${pile(view)}: 0, or 1 after a round refill)`);
        continue;
      }
      const action = neutralAction(view);
      assert.ok(action, `no neutral action at round ${view.public.round}`);
      view = await stepPlay(view, action);
    }
    if (!covered()) {
      throw new CoverageIncomplete(
        `below=${state.belowThreshold} exact3=${state.exactThree} ` +
        `atLeast4=${state.atLeastFour} postTakeBelow=${state.postTakeBelow} ` +
        `tookFishing=${state.tookFishing} harvest=${state.harvestChecked}; transitions: ${state.transitions.join(" | ")}`,
      );
    }
    assert.equal(view.public.players[1].played_cards.includes("D054"), false,
      "the other seat never holds D054");
    return state;
  }

  let attempts = [];
  let done = false;
  for (let attempt = 0; attempt < 12 && !done; attempt++) {
    try {
      const evidence = await runAttempt();
      console.log("D054 independent round receipts:", evidence.transitions.join(" | "));
      done = true;
    } catch (error) {
      if (!(error instanceof CoverageIncomplete)) throw error;
      attempts.push(`attempt ${attempt + 1} (seed ${seed}): ${error.message}`);
      if (attempt < 11) {
        const redealt = await dealFrom(seed + 1);
        view = redealt.view;
        seed = redealt.seed;
      }
    }
  }
  assert.ok(done, `D054 round-start coverage incomplete after 12 deals:\n${attempts.join("\n")}`);

  const snapshot = view;
  const raw = (await api("/api/save", {})).save_text;
  const loaded = await loadSaveText(ctx, raw);
  assert.deepEqual(loaded.public, snapshot.public);
  assert.equal((await api("/api/save", {})).save_text, raw, "canonical replay and identical re-save");
  assert.deepEqual(errors, []);
});
