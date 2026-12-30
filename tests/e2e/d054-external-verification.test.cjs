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
// When the owner is the start player the pile in the view is the dispatch
// pile; when the CPU moved first, a fired gain proves nobody took Fishing
// after the owner's last placement, so the dispatch pile is inferred as
// the previous view's pile + 1 refill. Feeding steps are bounded-checked
// only (their exact food/grain spend is the harvest system's business);
// breeding steps are asserted strictly. This covers, in one legal game:
//   - D054-not-triggered: pile 2 (and pile 1 after the owner's take) -> +0
//   - D054-normal: pile exactly 3 -> +1, and pile >= 4 -> +1 (distinguished)
//   - no mid-round firing: owner actions inside a round change food only
//     by the action itself; taking Fishing pays exactly the pile, no +1
//   - the pile is not depleted by the card (it stands at >= 3 in the view
//     that received the gain, and only grows by the round refill)
//   - repeated round starts (the gain is evaluated every round)
//   - save -> reload keeps round, supplies, played cards and the pile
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
const {playMinor, playOccupation, saveReload, start} = require("./support/verify-batch2.cjs");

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
const pile = view => view.public.accumulations?.fishing ?? 0;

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
      feedingCost: null,
      belowThreshold: false,
      exactThree: false,
      atLeastFour: false,
      postTakeBelow: false,
      transitions: [],
    };
    const covered = () => state.belowThreshold && state.exactThree && state.atLeastFour &&
      state.postTakeBelow && state.tookFishing;

    // Assert one step's owner-food delta. `actionFood` is the played
    // action's own food effect (+pile for Fishing, +2 for Day Laborer, the
    // setup occupation's on-play gain, ...). On a round-start transition
    // after D054 is played (including the play that ends the round), add
    // the expected D054 gain judged from the pile in the new view.
    function checkStep(prev, next, actionFood, {isFeeding = false, viaD054Play = false, actionSpace = ""} = {}) {
      const delta = owner(next).supply.food - owner(prev).supply.food;
      let expected = actionFood - (isFeeding ? state.feedingCost : 0);
      const roundChanged = next.public.round !== prev.public.round;
      let skip = false;
      if (roundChanged) {
        assert.equal(next.public.round, prev.public.round + 1,
          `round advances by one (${prev.public.round} -> ${next.public.round})`);
        if (state.d054Played || viaD054Play) {
          // The round-start gain (after removing this step's own action
          // effect and any harvest feeding) must be exactly 0 or 1.
          const gainPart = delta - actionFood + (isFeeding ? state.feedingCost : 0);
          assert.ok(gainPart === 0 || gainPart === 1,
            `D054 round-start gain must be 0 or 1 at round ${next.public.round} ` +
            `(got ${gainPart}; pile prev=${pile(prev)} next=${pile(next)})`);
          if (next.public.start_player === 0) {
            // Owner moves first: the visible pile is the dispatch pile.
            assert.equal(gainPart, pile(next) >= 3 ? 1 : 0,
              `direct round-start gain mismatch at round ${next.public.round} pile=${pile(next)}`);
            state.transitions.push(
              `round ${next.public.round}: direct pile=${pile(next)} gain=${gainPart}`,
            );
            if (pile(next) <= 2) {
              state.belowThreshold = true;
              if (state.tookFishing) state.postTakeBelow = true;
            }
            if (pile(next) === 3) state.exactThree = true;
            if (pile(next) >= 4) state.atLeastFour = true;
          } else {
            // CPU moved first, so it may already have taken Fishing. A
            // fired gain proves nobody took Fishing after the owner's
            // last placement of the previous round (otherwise the
            // dispatch pile would be 1), so the dispatch pile is the
            // previous view's pile (+1 refill), or 0+1 after the owner's
            // own Fishing take.
            state.transitions.push(
              `round ${next.public.round}: inferred gain=${gainPart} prevPile=${pile(prev)}`,
            );
            if (gainPart === 1) {
              const dispatch = (actionSpace === "fishing" ? 0 : pile(prev)) + 1;
              assert.ok(dispatch >= 3,
                `gain fired but inferred dispatch pile ${dispatch} < 3 at round ${next.public.round}`);
              if (dispatch === 3) state.exactThree = true;
              if (dispatch >= 4) state.atLeastFour = true;
            }
          }
          skip = true;
        }
      } else if (!isFeeding) {
        // Inside a round the pile can only shrink (someone took Fishing);
        // it never grows between round starts, and D054 never touches it.
        if (pile(next) > pile(prev)) {
          assert.fail(`Fishing pile grew mid-round ${pile(prev)} -> ${pile(next)}`);
        }
      }
      if (!skip) {
        assert.equal(delta, expected,
          `owner food delta at round ${prev.public.round}->${next.public.round} ` +
          `(pile=${pile(next)}, actionFood=${actionFood}, feeding=${isFeeding}): ` +
          `expected ${expected}, got ${delta}`);
      }
      return next;
    }

    async function stepPlay(prev, action) {
      assert.equal(prev.decision, null, `unexpected decision ${prev.decision?.type}`);
      const next = await api("/api/play", {space: action.space, detail: action.detail});
      return checkStep(prev, next, action.food, {actionSpace: action.space});
    }

    async function stepHarvest(prev) {
      if (prev.harvest.phase === "feeding") {
        // Feeding may spend stored food, grain or vegetables depending on
        // stocks, so the exact food delta is not D054's to dictate. What
        // must hold: feeding never gains stored food, spends at most one
        // food per family member from the store, and a round-start gain
        // riding on the same step adds at most 1. The transition is not
        // counted as D054 evidence (the breeding step, when present, is
        // asserted strictly instead).
        const fam = owner(prev).family;
        const next = await api("/api/harvest", {feeding: FEEDING});
        const delta = owner(next).supply.food - owner(prev).supply.food;
        if (next.public.round !== prev.public.round) {
          assert.ok(delta >= -fam && delta <= 1,
            `feeding+round-start delta ${delta} outside [-${fam}, 1] at round ${next.public.round}`);
          state.transitions.push(
            `round ${next.public.round}: harvest-feeding transition delta=${delta}`,
          );
        } else {
          assert.ok(delta <= 0 && delta >= -fam,
            `feeding delta ${delta} outside [-${fam}, 0] at round ${prev.public.round}`);
        }
        return next;
      }
      assert.equal(prev.harvest.phase, "breeding", `harvest phase ${prev.harvest.phase}`);
      const next = await api("/api/harvest", {breeding: {births: []}});
      return checkStep(prev, next, 0, {actionSpace: "harvest-breeding"});
    }

    // Phase 1: play the setup occupation (clay 4, food 30 on play) via the
    // Lessons UI so the owner can afford D054 and every harvest feeding.
    let setupPlayed = false;
    for (let guard = 0; guard < 200 && !setupPlayed; guard++) {
      if (view.harvest) { view = await stepHarvest(view); continue; }
      assert.equal(view.decision, null, `unexpected decision ${view.decision?.type}`);
      if (view.legal.includes("lessons")) {
        const prev = view;
        view = await playOccupation(ctx, "E2E_SETUP_D054");
        assert.ok(owner(view).played_cards.includes("E2E_SETUP_D054"));
        // Use the measured food delta: the setup occupation's on-play
        // gains are fixture plumbing, not the behaviour under test.
        checkStep(prev, view, owner(view).supply.food - owner(prev).supply.food);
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
        view = await playMinor(ctx, "D054");
        assert.ok(owner(view).played_cards.includes("D054"), "D054 enters the played area");
        assert.equal(owner(prev).supply.clay - owner(view).supply.clay, 2, "D054 costs 2 clay");
        state.d054Played = true;
        checkStep(prev, view, 0, {viaD054Play: true, actionSpace: "meeting_place"});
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
    // standing until coverage completes or the game ends.
    for (let guard = 0; guard < 800 && !covered(); guard++) {
      if (view.harvest) { view = await stepHarvest(view); continue; }
      if (view.public.finished) break;
      assert.equal(view.decision, null, `unexpected decision ${view.decision?.type}`);
      if (!state.tookFishing && state.exactThree && state.atLeastFour &&
          view.legal.includes("fishing") && pile(view) >= 3) {
        const take = pile(view);
        state.tookFishing = true;
        view = await stepPlay(view, {space: "fishing", detail: "None", food: take});
        assert.ok(pile(view) <= 1,
          `taking Fishing empties the pile (now ${pile(view)}: 0, or 1 after a round refill)`);
        continue;
      }
      if (view.public.start_player !== 0 && view.legal.includes("meeting_place")) {
        // Reclaim the start player (bare Meeting Place use) so later
        // round-start transitions are judged from the owner's first view.
        view = await stepPlay(view, {space: "meeting_place", detail: "None", food: 0});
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
        `tookFishing=${state.tookFishing}; transitions: ${state.transitions.join(" | ")}`,
      );
    }
    assert.equal(view.public.players[1].played_cards.includes("D054"), false,
      "the other seat never holds D054");
    return state;
  }

  let attempts = [];
  let done = false;
  for (let attempt = 0; attempt < 3 && !done; attempt++) {
    try {
      await runAttempt();
      done = true;
    } catch (error) {
      if (!(error instanceof CoverageIncomplete)) throw error;
      attempts.push(`attempt ${attempt + 1} (seed ${seed}): ${error.message}`);
      if (attempt < 2) {
        const redealt = await dealFrom(seed + 1);
        view = redealt.view;
        seed = redealt.seed;
      }
    }
  }
  assert.ok(done, `D054 round-start coverage incomplete after 3 deals:\n${attempts.join("\n")}`);

  // Save -> reload: the restored state matches the live one.
  const snapshot = view;
  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.round, snapshot.public.round);
    assert.deepEqual(loaded.public.players[0].supply, snapshot.public.players[0].supply);
    assert.ok(loaded.public.players[0].played_cards.includes("D054"));
    assert.equal(loaded.public.accumulations?.fishing ?? 0, pile(snapshot));
    assert.equal(loaded.public.start_player, snapshot.public.start_player);
  });
  assert.deepEqual(errors, []);
});
