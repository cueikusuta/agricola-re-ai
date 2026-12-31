"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {driveUntil, finishHarvest, playMinor, playOccupation, saveReload, setupOccupation, start} =
  require("./support/verify-batch7.cjs");

// E047 樹液採取器 (Syrup Tap) — Web-route proof for the two card-hosted wood
// spaces that the merged browser evidence (PR #4513) left unproven:
// - C162 森林所有者's `forest_owner` (owner use grants 4 wood; the C162 browser
//   test does not play E047 and the E047 Rust ForestOwner test injects a
//   pre-played fixture),
// - A162 森の監督者's `forest_clay_gap` (owner-only gap between Forest and Clay
//   Pit; one use grants 3 wood + 2 clay; no test exercised the gap trigger at
//   all).
// Both spaces are in the implemented trigger list (`src/cards/per_card/e047.rs`).
// Everything here runs the real registry cards through the live engine and the
// browser UI (normal deal, real costs, real placements, canonical save/reload);
// synthetic setup occupations only supply E047's printed cost (1 wood + 1
// stone) and harvest food, plus one post-play OnPlayGain wood grant used as the
// card-inflow negative (wood granted by a card is not "gained from an action
// space", BGG thread 3448283).
const CARD = "E047";
const TRIGGER_SPACES = ["forest", "copse", "grove", "forest_clay_gap", "forest_owner"];
const WOOD_ONLY_SPACES = ["forest", "copse", "grove"];
const owner = v => v.public.players[0];
const quietNonWood = [
  "reed_bank", "clay_pit", "hollow", "grain_seeds", "western_quarry", "eastern_quarry",
  "vegetable_seeds",
];
const foodNonWood = ["fishing", "traveling_players", "day_laborer"];
const nonFoodNonWood = v => {
  const id = quietNonWood.find(s => v.legal.includes(s));
  if (id) return [id, "None"];
  if (v.legal.includes("meeting_place") && !(v.public.accumulations.meeting_place > 0)) {
    return ["meeting_place", "None"];
  }
  return null;
};
const fallbackNonWood = v => {
  const id = foodNonWood.find(s => v.legal.includes(s));
  return id ? [id, "None"] : null;
};
const quiet = v => nonFoodNonWood(v) ?? fallbackNonWood(v);
// Post-E047 filler fallback: an extra seat-0 action on a not-yet-used trigger
// space is legal play, but it must be counted into the round's expected E047
// food (the round ledger tracks `gains` for exactly that).
const countedTriggerFallback = (v, usedBySeat0, spaces = TRIGGER_SPACES) => {
  const id = spaces.find(s => v.legal.includes(s) && !usedBySeat0.has(s));
  return id ? [id, "None"] : null;
};
const turn = (v, space) => v.legal.includes(space) &&
  v.public.active_player === 0 && !v.harvest && !v.decision;
const readyLessons = v => turn(v, "lessons") || turn(v, "extra_lessons");
const lessonsOf = v => v.legal.includes("lessons") ? "lessons" : "extra_lessons";
const supplyOf = view => (view.harvest ? view.harvest.preview.players[0] : owner(view)).supply;

// Surface failures as GitHub check annotations: the shard job log itself is
// not reachable from the authoring environment, while annotations are. The
// selected-file run uses a single worker, so no log prefix breaks parsing.
function annotate(name, error, context) {
  const message = String(error && error.message ? error.message : error)
    .replace(/%/g, "%25").replace(/\r/g, " ").replace(/\n/g, " ")
    .slice(0, 480);
  // Very long workflow-command lines silently fail to become annotations,
  // so the context is capped; the periodic ::notice:: round trace already
  // carries the full history.
  const state = context ? ` [${context.slice(0, 220)}]` : "";
  process.stdout.write(`::error title=E047 ${name}::${message}${state}\n`);
}

function gameState(v) {
  if (!v || !v.public) return "no view";
  return `round=${v.public.round} active=${v.public.active_player} ` +
    `placed0=${v.public.workers_placed[0]} legal=[${(v.legal ?? []).slice(0, 10).join(",")}]`;
}

function e047Records(v, seat = 0) {
  return Object.entries(v.public.players[seat].round_space_deliveries ?? {})
    .flatMap(([round, entries]) => entries.filter(x => x.card_id === CARD)
      .map(x => ({round: Number(round), payload: x.payload})))
    .sort((a, b) => a.round - b.round);
}

function assertMarkers(v, rounds) {
  assert.deepEqual(
    e047Records(v, 0),
    rounds.map(round => ({round, payload: {good: {good: "food", amount: 1}}}))
  );
  assert.equal(v.public.players.slice(1).some(p => Object.values(p.round_space_deliveries ?? {})
    .flat().some(x => x.card_id === CARD)), false, "only seat 0 holds E047 markers");
}

async function replay(ctx, view, expected) {
  const raw = (await ctx.api("/api/save", {})).save_text;
  const before = JSON.parse(raw);
  assert.ok(before.game.log.integrity_hash);
  const restored = await saveReload(ctx, loaded => {
    assert.deepEqual(loaded.public, view.public);
    assertMarkers(loaded, expected);
  });
  const after = JSON.parse((await ctx.api("/api/save", {})).save_text);
  assert.equal(after.game.log.integrity_hash, before.game.log.integrity_hash);
  return restored;
}

async function useSpaceUi(ctx, space) {
  await ctx.reload();
  await ctx.openSpace(space);
  const res = await ctx.uiPost("/api/play", () => ctx.page.locator("#confirm").click());
  assert.equal(res.ok, true, res.text);
  return res.view;
}

// Per-round seat-0 accounting: counts every seat-0 action on a trigger space
// (intentional use or filler fallback), tracks filler food, and asserts the
// exact next-round receipt at every observed round boundary. Feeding applies
// only when the round staged a harvest; seat 0's family does not change.
function newRoundLedger() {
  return {round: null, roundFood: 0, feeding: 0, sawHarvest: false,
    gains: 0, nativeFood: 0, usedBySeat0: new Set()};
}

function ledgerPrime(ledger, v) {
  ledger.round = v.public.round;
  ledger.roundFood = owner(v).supply.food;
  ledger.feeding = owner(v).family * 2;
  ledger.sawHarvest = false;
  ledger.gains = 0;
  ledger.nativeFood = 0;
  ledger.usedBySeat0 = new Set();
}

function ledgerObserveRound(ledger, v, label) {
  if (ledger.round === v.public.round) return;
  const feeding = ledger.sawHarvest ? ledger.feeding : 0;
  assert.equal(owner(v).supply.food,
    ledger.roundFood + ledger.nativeFood + ledger.gains - feeding,
    `${label}: round ${ledger.round + 1} collected exactly ${ledger.gains} E047 food net feeding`);
  assertMarkers(v, []);
  ledgerPrime(ledger, v);
}

// One counted seat-0 filler action: strict non-wood quiet space first, then a
// not-yet-used trigger space from `spaces` (counted). Returns the post-action
// view; may cross into a harvest-staged view.
async function ledgerFiller(ctx, ledger, v, spaces) {
  const action = quiet(v) ?? countedTriggerFallback(v, ledger.usedBySeat0, spaces);
  assert.ok(action, `no filler action in round ${ledger.round}`);
  if (TRIGGER_SPACES.includes(action[0])) {
    ledger.usedBySeat0.add(action[0]);
    ledger.gains += 1;
    const view = await useSpaceUi(ctx, action[0]);
    if (view.public.round === ledger.round) {
      // A response that already crossed the (harvest-less) round boundary
      // consumed the scheduled food; the boundary observation below asserts
      // the exact receipt instead.
      assertMarkers(view.harvest ? {public: view.harvest.preview} : view,
        Array(ledger.gains).fill(ledger.round + 1));
    }
    return view;
  }
  if (action[0] === "day_laborer") ledger.nativeFood += 2;
  else if (foodNonWood.includes(action[0])) ledger.nativeFood += v.public.accumulations[action[0]] ?? 0;
  return ctx.api("/api/play", {space: action[0], detail: action[1] ?? "None"});
}

test("E047: C162 forest_owner owner use schedules exactly 1 food for the next round (web route)", {
  timeout: 360000,
}, async t => {
  let ctx = null;
  let view = null;
  let progress = "start";
  try {
    const setup = "E2E_SETUP_E047_FO";
    const woodGrant = "E2E_SETUP_E047_FO_W3";
    const definitions = {
      [setup]: setupOccupation(setup, {wood: 1, stone: 1, food: 30}),
      [woodGrant]: setupOccupation(woodGrant, {wood: 3}),
    };
    ctx = await start(t, {players: 4, cardIds: [CARD, "C162", setup, woodGrant], definitions});
    progress = `dealt seed=${ctx.seed}`;
    view = await driveUntil(ctx.api, ctx.view, readyLessons, quiet);
    view = await playOccupation(ctx, setup, lessonsOf(view));
    progress = "setup played";
    view = await driveUntil(ctx.api, view, v => turn(v, "meeting_place") && v.public.round <= 11, quiet);
    view = await playMinor(ctx, CARD);
    assert.ok(owner(view).played_cards.includes(CARD));
    assertMarkers(view, []);
    progress = `E047 played r${view.public.round}`;

    // Card-inflow negative: an occupation played after E047 grants 3 wood
    // through its OnPlayGain effect. That wood comes from the card, not an
    // action space, so no E047 marker may appear.
    view = await driveUntil(ctx.api, view, readyLessons, quiet);
    const woodBeforeGrant = owner(view).supply.wood;
    view = await playOccupation(ctx, woodGrant, lessonsOf(view));
    assert.equal(owner(view).supply.wood, woodBeforeGrant + 3, "OnPlayGain wood lands");
    assertMarkers(view, []);
    progress = `woodGrant played r${view.public.round}`;

    view = await driveUntil(ctx.api, view, readyLessons, quiet);
    view = await playOccupation(ctx, "C162", lessonsOf(view));
    assert.ok(owner(view).played_cards.includes("C162"));
    assertMarkers(view, []);
    progress = `C162 played r${view.public.round}`;

    // The owner uses forest_owner through the real browser form: +4 wood in
    // one action must schedule exactly 1 food on the next round space. The
    // use may be seat 0's first placement of the round or a later one.
    const ledger = newRoundLedger();
    let sawOwnerUse = false;
    let sawOpponentVisit = false;
    for (let guard = 0; guard < 16 && !sawOwnerUse && view.public.round <= 12; guard++) {
      if (view.harvest) {
        ledger.sawHarvest = true;
        view = await finishHarvest(ctx.api, view);
      }
      if (view.public.finished) break;
      if (ledger.round === null) ledgerPrime(ledger, view);
      ledgerObserveRound(ledger, view, "forest_owner wait");
      assert.equal(view.decision, null);
      if (!turn(view, "forest_owner")) {
        const occ = (view.public.space_occupants ?? {}).forest_owner ?? 0;
        if (occ > 0 && !ledger.usedBySeat0.has("forest_owner")) {
          assertMarkers(view, Array(ledger.gains).fill(ledger.round + 1));
          sawOpponentVisit = true;
        }
        view = await ledgerFiller(ctx, ledger, view, WOOD_ONLY_SPACES);
        continue;
      }
      const round = ledger.round;
      const woodBefore = owner(view).supply.wood;
      ledger.usedBySeat0.add("forest_owner");
      ledger.gains += 1;
      view = await useSpaceUi(ctx, "forest_owner");
      assert.equal(supplyOf(view).wood, woodBefore + 4, "the C162 owner gains 4 wood");
      if (view.public.round === round) {
        // Same boundary rule: only assert the scheduled marker while the
        // response is still inside the trigger round.
        const expected = Array(ledger.gains).fill(round + 1);
        assertMarkers(view.harvest ? {public: view.harvest.preview} : view, expected);
        if (!view.harvest) view = await replay(ctx, view, expected);
      }
      while (view.public.round === round && !view.public.finished) {
        if (view.harvest) {
          ledger.sawHarvest = true;
          view = await finishHarvest(ctx.api, view);
          continue;
        }
        view = await ledgerFiller(ctx, ledger, view, WOOD_ONLY_SPACES);
      }
      assert.equal(view.public.round, round + 1, "the forest_owner round ends");
      ledgerObserveRound(ledger, view, "forest_owner round");
      sawOwnerUse = true;
      view = await replay(ctx, view, []);
      progress = `forest_owner used r${round}, collected r${view.public.round}`;
    }
    assert.equal(sawOwnerUse, true, "seat 0 used forest_owner through the web route");
    assert.deepEqual(ctx.errors, []);
    process.stdout.write(`::notice title=E047 forest_owner::verified via web route ${progress}\n`);
  } catch (error) {
    annotate("forest_owner", error, `${progress} | ${gameState(view)}`);
    throw error;
  }
});

test("E047: A162 forest_clay_gap grants 3 wood but schedules exactly 1 food per use (web route)", {
  timeout: 600000,
}, async t => {
  let ctx = null;
  let view = null;
  let progress = "start";
  try {
    const setup = "E2E_SETUP_E047_GAP";
    const definitions = {[setup]: setupOccupation(setup, {wood: 1, stone: 1, food: 30})};
    ctx = await start(t, {players: 4, cardIds: [CARD, "A162", setup], definitions});
    progress = `dealt seed=${ctx.seed}`;
    view = await driveUntil(ctx.api, ctx.view, readyLessons, quiet);
    view = await playOccupation(ctx, setup, lessonsOf(view));
    view = await driveUntil(ctx.api, view, v => turn(v, "meeting_place") && v.public.round <= 11, quiet);
    view = await playMinor(ctx, CARD);
    assert.ok(owner(view).played_cards.includes(CARD));
    assertMarkers(view, []);
    view = await driveUntil(ctx.api, view, readyLessons, quiet);
    view = await playOccupation(ctx, "A162", lessonsOf(view));
    assert.ok(owner(view).played_cards.includes("A162"));
    progress = `A162 played r${view.public.round}`;

    // The gap is legal for the A162 owner as soon as Forest and Clay Pit both
    // hold occupants this round -- any occupant counts, seat 0 included. The
    // previous approaches (seat 0 occupying both sources with only two
    // workers; waiting for the AI seats to occupy them) each starve the gap
    // of a worker, so the deterministic path is: grow the family once, then
    // in one round open Clay Pit, open Forest (a counted E047 trigger use),
    // and use the gap with the third worker. Every seat-0 action is still
    // counted, so the round-boundary food receipt stays exact.
    let sawGapUse = false;
    const trace = [];
    // The no-room growth space is a round card revealed only in rounds 12-13,
    // so growth lands in round 12 and Clay Pit + Forest + gap complete in
    // round 13 (the engine counts any occupant on the two source spaces).
    for (let guard = 0; guard < 12 && !sawGapUse && view.public.round <= 13; guard++) {
      const line = `r${view.public.round} sp=${view.public.start_player} ` +
        `fam=${owner(view).family} ` +
        `f=${view.public.space_occupants?.forest ?? 0}/c=${view.public.space_occupants?.clay_pit ?? 0} ` +
        `q=${view.public.work_quota?.[0] ?? "?"} gr=${view.legal.includes("family_growth_no_room")} ` +
        `gap=${view.legal.includes("forest_clay_gap")}`;
      trace.push(line);
      if (guard % 2 === 0) {
        process.stdout.write(`::notice title=E047 trace::${trace.slice(-3).join(" | ")}\n`);
      }
      if (view.harvest) view = await finishHarvest(ctx.api, view);
      if (view.public.finished) break;
      assert.equal(view.decision, null);
      const round = view.public.round;
      const roundFood = owner(view).supply.food;
      let nativeFood = 0;
      let gains = 0;
      const usedBySeat0 = new Set();
      const expectedMarkers = () => Array(gains).fill(round + 1);

      while (view.public.round === round && !view.harvest && !view.public.finished) {
        // Opponent-only occupation of a trigger space never adds markers.
        const occ = view.public.space_occupants ?? {};
        if (TRIGGER_SPACES.some(s => (occ[s] ?? 0) > 0 && !usedBySeat0.has(s))) {
          assertMarkers(view.harvest ? {public: view.harvest.preview} : view, expectedMarkers());
        }
        if (view.legal.includes("forest_clay_gap") && !usedBySeat0.has("forest_clay_gap")) {
          const beforeWood = supplyOf(view).wood;
          const beforeClay = supplyOf(view).clay;
          usedBySeat0.add("forest_clay_gap");
          view = await useSpaceUi(ctx, "forest_clay_gap");
          assert.equal(supplyOf(view).wood, beforeWood + 3, "the gap grants 3 wood");
          assert.equal(supplyOf(view).clay, beforeClay + 2, "the gap grants 2 clay");
          gains += 1;
          sawGapUse = true;
          progress = `gap used r${view.public.round}`;
          if (view.public.round === round) {
            assertMarkers(view.harvest ? {public: view.harvest.preview} : view, expectedMarkers());
            if (!view.harvest) view = await replay(ctx, view, expectedMarkers());
          }
          continue;
        }
        // Deterministic gap reach: grow the family once (no room needed) so
        // seat 0 holds three workers, then occupy BOTH source spaces in one
        // round -- the engine counts any occupant on Forest/Clay Pit, seat 0
        // included -- and still have the third worker for the gap itself.
        // The AI seats take the growth space in their first batch every
        // round, but the start player rotates every four rounds; on seat 0's
        // start-player round it acts before any AI seat and the growth space
        // is still free. Until then the wait chain below fills the rounds.
        if (owner(view).family < 3 && view.legal.includes("family_growth_no_room")) {
          usedBySeat0.add("family_growth_no_room");
          view = await ctx.api("/api/play", {space: "family_growth_no_room", detail: "None"});
          progress = `r${round} seat0 grows to family ${owner(view).family}`;
          continue;
        }
        if (owner(view).family >= 3) {
          if (view.legal.includes("clay_pit") && !usedBySeat0.has("clay_pit")) {
            usedBySeat0.add("clay_pit");
            view = await ctx.api("/api/play", {space: "clay_pit", detail: "None"});
            progress = `r${round} f=${occ.forest ?? 0}/c=${occ.clay_pit ?? 0} seat0 opens clay_pit`;
            continue;
          }
          if (view.legal.includes("forest") && !usedBySeat0.has("forest")) {
            const beforeWood = supplyOf(view).wood;
            const pile = view.public.accumulations.forest ?? 0;
            usedBySeat0.add("forest");
            view = await useSpaceUi(ctx, "forest");
            assert.equal(supplyOf(view).wood, beforeWood + pile, "forest grants the accumulated wood");
            gains += 1;
            if (view.public.round === round) {
              assertMarkers(view.harvest ? {public: view.harvest.preview} : view, expectedMarkers());
            }
            progress = `r${round} f=${occ.forest ?? 0}/c=${occ.clay_pit ?? 0} seat0 opens forest`;
            continue;
          }
        }
        // Wait strategy: food-yielding spaces first (tracked as nativeFood),
        // then neutral accumulating spaces, then copse/grove (counted trigger
        // uses), then Meeting Place. Forest and Clay Pit are never taken by
        // seat 0 while the gap is still unused, so the AI seats occupy them
        // and the gap opens for seat 0's remaining worker.
        const wait = ["fishing", "traveling_players", "day_laborer"]
          .find(s => view.legal.includes(s) && !usedBySeat0.has(s));
        if (wait) {
          usedBySeat0.add(wait);
          nativeFood += wait === "day_laborer"
            ? 2
            : (view.public.accumulations[wait] ?? 0);
          progress = `r${round} f=${occ.forest ?? 0}/c=${occ.clay_pit ?? 0} ` +
            `seat0 waits on ${wait}`;
          view = await ctx.api("/api/play", {space: wait, detail: "None"});
          continue;
        }
        const park = ["reed_bank", "hollow", "grain_seeds", "western_quarry",
          "eastern_quarry", "vegetable_seeds"]
          .find(s => view.legal.includes(s) && !usedBySeat0.has(s));
        if (park) {
          usedBySeat0.add(park);
          progress = `r${round} seat0 parks on ${park}`;
          view = await ctx.api("/api/play", {space: park, detail: "None"});
          continue;
        }
        const last = countedTriggerFallback(view, usedBySeat0, ["copse", "grove"]);
        if (last) {
          usedBySeat0.add(last[0]);
          gains += 1;
          progress = `r${round} seat0 fills ${last[0]}`;
          view = await useSpaceUi(ctx, last[0]);
          if (view.public.round === round) {
            assertMarkers(view.harvest ? {public: view.harvest.preview} : view, expectedMarkers());
          }
          continue;
        }
        break;
      }

      if (view.public.round === round) {
        // Mirrors the engine's owed computation (harvest.rs): adults 2,
        // newborns 1, so the growth round's newborn is charged correctly.
        const feeding = view.harvest
          ? ((p) => (p.family - (p.newborns ?? 0)) * 2 + (p.newborns ?? 0) * 1)(
              view.harvest.preview.players[0])
          : 0;
        for (let i = 0; i < 40 && view.public.round === round; i++) {
          assert.equal(view.decision, null);
          if (view.harvest) {
            const preview = view.harvest.preview.players[0];
            assert.equal(preview.supply.food, roundFood + nativeFood,
              "pre-feeding stock with actual action food");
            assert.ok(preview.supply.food >= feeding, "stored food covers ordinary feeding");
            view = await finishHarvest(ctx.api, view);
          } else {
            throw Error("expected staged harvest at final work, not an additional unaccounted placement");
          }
        }
        assert.equal(view.public.round, round + 1);
        assert.equal(owner(view).supply.food, roundFood + nativeFood - feeding + gains,
          `round ${round + 1} collects exactly ${gains} E047 food net ordinary feeding`);
        assertMarkers(view, []);
      } else {
        assert.equal(view.public.round, round + 1);
        assert.equal(owner(view).supply.food, roundFood + nativeFood + gains,
          "non-harvest round boundary grants exactly the counted E047 food");
        assertMarkers(view, []);
      }
      if (gains > 0) view = await replay(ctx, view, []);
    }
    assert.equal(sawGapUse, true, "seat 0 used forest_clay_gap through the web route");
    assert.deepEqual(ctx.errors, []);
    process.stdout.write(`::notice title=E047 forest_clay_gap::verified via web route ${progress}\n`);
  } catch (error) {
    annotate("forest_clay_gap", error,
      `${progress} | trace: ${trace.slice(-5).join(" | ")} | ${gameState(view)}`);
    throw error;
  }
});
