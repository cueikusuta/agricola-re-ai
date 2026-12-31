"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {applyView, base, client, openBrowser} = require("./optional-choice-helpers.cjs");
const {finishHarvestApi, owner} = require("./support/web-card-batch.cjs");

// C151 種まきの指導者 (Sowing Director) is held out of the normal CardPool, so
// the ledger records Web `not_run (pool-held)` and the existing
// tests/e2e/c151-sowing-director.test.cjs only proves that exclusion. This test
// verifies the printed effect on the real Web UI instead: C151 is dealt through
// the pre-existing test-only `card_set` parameter of /api/new (no production
// endpoint was added, and no state, resource, pending or hash was injected),
// played from the hand at Lessons, earned by ANOTHER seat's use of the Grain
// Utilization space, and spent by the human through the canonical granted-Sow
// editor.
//
// Two facts of the implementation drive the fixture:
//   * Grain Utilization is not a base space (src/model/board_types.rs BASE). It
//     is revealed by exactly one card of the 14-card round deck, so the round in
//     which C151 can fire depends on the seed. The probe below therefore plays
//     ordinary turns and gives up on seeds whose reveal comes too late.
//   * The grant is pushed into `granted_actions` only while the owner can sow
//     (src/card_events/dispatch/after_worker.rs C151SowInstructor), so the human
//     is brought to two empty fields plus one grain before a grant is accepted.

const PLAYERS = 4;
const PROBE_BUDGET_MS = 150000;
const MAX_PROBE_ACTIONS = 40;
// Seeds whose round deck reveals Grain Utilization later than this are skipped:
// the probe would spend its whole budget waiting for a trigger.
const ABANDON_AFTER_ROUND = 7;

// Same shape as the definition registered in src/cards/band_c.rs (occupation,
// no cost, 0 points, C151SowInstructor interrupt, `post_play` defaults to the
// played area).
const C151 = {
  id: "C151",
  kind: "occupation",
  cost: [],
  points: 0,
  effects: [{OtherPlayerInterruptCard: {kind: "c151_sow_instructor"}}],
};

// Inert fillers: a `minimum_round: 14` prerequisite can never be satisfied
// before the round-14 boundary that ends the game, so no other card can sow,
// grant an action, or move a resource. That keeps every observed delta
// attributable to C151. `CardSet::validate` needs at least seven cards of each
// kind per player.
function fillerDefinitions() {
  const definitions = [];
  const kinds = [["occupation", "E2E_C151_OCC"], ["minor_improvement", "E2E_C151_MIN"]];
  for (const [kind, prefix] of kinds) {
    for (let index = 0; index < PLAYERS * 7; index++) {
      definitions.push({
        id: `${prefix}_${index}`,
        kind,
        cost: [],
        points: 0,
        effects: [{Prerequisite: {rule: {minimum_round: 14}}}],
      });
    }
  }
  return definitions;
}
const FILLERS = fillerDefinitions();
const OCCUPATION_PREFIX = "E2E_C151_OCC_";

// Spaces the shipped UI plays with a plain #confirm click (the pattern proven
// by tests/e2e/e140-carter.test.cjs, e118 and e121). The triggering action has
// to be one of these so the UI replay performs the very same ordinary action
// the probe used; `grain_utilization` itself is never chosen by the human, so
// any grant observed must come from another seat.
const UI_SIMPLE_SPACES = [
  "fishing", "day_laborer", "grain_seeds", "forest", "copse", "grove",
  "clay_pit", "hollow", "reed_bank", "western_quarry", "eastern_quarry",
];
// Filler actions that never touch a crop or a field, so the human keeps a legal
// Sow ready for the C151 grant.
const RESERVE_SPACES = ["fishing", "day_laborer", "forest", "clay_pit", "reed_bank"];

const FARM_COLS = 5;
const FARM_CELLS = 25;

function neighborCells(index) {
  const row = Math.floor(index / FARM_COLS);
  const column = index % FARM_COLS;
  const cells = [];
  if (row > 0) cells.push(index - FARM_COLS);
  if (row < FARM_COLS - 1) cells.push(index + FARM_COLS);
  if (column > 0) cells.push(index - 1);
  if (column < FARM_COLS - 1) cells.push(index + 1);
  return cells;
}

const c151Grants = view => (owner(view).granted_actions || [])
  .filter(action => action.kind === "sow" && action.source_card === "C151").length;

const emptyFieldCells = view => owner(view).farm
  .flatMap((cell, index) => cell.tile && cell.tile.Field
    && cell.tile.Field.crop === null && cell.tile.Field.remaining === 0 ? [index] : []);

const fieldCells = view => owner(view).farm
  .flatMap((cell, index) => cell.tile && cell.tile.Field ? [index] : []);

// The ordinary Farmland action keeps the printed adjacency rule
// (`plow_at(.., adjacent = true)`), so the second field has to touch the first.
function plowTarget(view) {
  const farm = owner(view).farm;
  const free = farm
    .flatMap((cell, index) => cell.tile === "Empty" && !cell.stable ? [index] : []);
  const fields = fieldCells(view);
  if (fields.length === 0) return free[0];
  return free.find(index => neighborCells(index).some(cell => fields.includes(cell)));
}

// The state the C151 test needs: the human owns the card, holds a supply crop,
// has two ordinary empty fields to choose between, still has the turn and an
// ordinary action available, and the grant arrived in the middle of a round in
// which a seat really used Grain Utilization.
function readyToChoose(view) {
  const player = owner(view);
  return view.public.active_player === 0 && !view.decision && !view.harvest
    && player.supply.grain >= 1 && player.supply.vegetable === 0
    && player.played_cards.includes("C151")
    && emptyFieldCells(view).length >= 2
    && view.legal.length > 0
    && view.public.used.includes("grain_utilization")
    && view.public.workers_placed.slice(1).every(count => count > 0);
}

// An ordinary human turn plan: play C151, plow two fields, hold one grain, then
// spend later workers on reserve spaces that never sow.
function plannedAction(view) {
  const player = owner(view);
  if (!player.played_cards.includes("C151")) {
    return view.legal.includes("lessons")
      ? ["lessons", {PlayOccupation: {card_id: "C151"}}]
      : null;
  }
  if (emptyFieldCells(view).length < 2 && view.legal.includes("farmland")) {
    const cell = plowTarget(view);
    if (cell !== undefined) return ["farmland", {Plow: {cell}}];
  }
  if (player.supply.grain < 1 && view.legal.includes("grain_seeds")) {
    return ["grain_seeds", "None"];
  }
  const space = RESERVE_SPACES.find(id => view.legal.includes(id))
    ?? UI_SIMPLE_SPACES.find(id => view.legal.includes(id));
  return space ? [space, "None"] : null;
}

// C151 cannot be dealt from the normal pool, so the pre-existing test-only
// `card_set` path is used the same way tests/e2e/support/web-card-batch.cjs
// deals held cards: deal a filler-only set first, then rebuild the very same
// pool with one of the human's own occupation slots replaced by C151. The deal
// shuffle (src/cards/card_set.rs CardState::deal) depends only on the seed and
// the pool size, so the replacement lands in exactly the slot that filler
// occupied and C151 is in the human hand for every probed seed.
async function dealC151(api, seed, stats) {
  try {
    const dealt = await api("/api/new", {
      players: PLAYERS, seed, budget: 1, card_set: {definitions: FILLERS},
    });
    const slot = (dealt.hand || []).find(id => id.startsWith(OCCUPATION_PREFIX));
    if (!slot) {
      stats.dealMiss++;
      return null;
    }
    const definitions = FILLERS.map(card => (card.id === slot ? C151 : card));
    const view = await api("/api/new", {
      players: PLAYERS, seed, budget: 1, card_set: {definitions},
    });
    if (!view.hand.includes("C151")) {
      stats.dealMiss++;
      return null;
    }
    stats.deals++;
    return {definitions, view};
  } catch (error) {
    if (stats.dealErrors.length < 2) {
      stats.dealErrors.push(String(error && error.message || error).slice(0, 140));
    }
    return null;
  }
}

// Play ordinary turns on one seed until a CPU seat's Grain Utilization use
// hands the human a Sow that the human can actually choose with.
async function playProbe(api, seed, deal, stats, deadline) {
  const actions = [];
  let view = deal.view;
  let grants = 0;
  let sawSowSpace = false;
  for (let step = 0; step < MAX_PROBE_ACTIONS; step++) {
    if (view.public.finished) break;
    if (view.harvest) {
      try {
        view = await finishHarvestApi(api, view);
      } catch (error) {
        // An unexpected harvest phase is ordinary game flow this fixture does
        // not model; skip the seed instead of guessing an answer.
        if (stats.harvestErrors.length < 2) {
          stats.harvestErrors.push(String(error && error.message || error).slice(0, 140));
        }
        return null;
      }
      continue;
    }
    if (view.decision) {
      stats.decisions++;
      return null;
    }
    const choice = plannedAction(view);
    if (!choice) {
      stats.noAction++;
      return null;
    }
    const [space, detail] = choice;
    let next;
    try {
      next = await api("/api/play", {space, detail});
    } catch (error) {
      if (stats.playErrors.length < 2) {
        stats.playErrors.push(`${space}: ${String(error && error.message || error).slice(0, 140)}`);
      }
      return null;
    }
    actions.push({space, detail});
    stats.plays++;
    sawSowSpace = sawSowSpace || next.public.used.includes("grain_utilization")
      || next.available.includes("grain_utilization");
    if (next.public.used.includes("grain_utilization")) {
      stats.sowUses++;
      const holder = owner(next);
      if (holder.supply.grain >= 1 && emptyFieldCells(next).length >= 1) {
        stats.usableSowUses++;
      }
    }
    const nextGrants = c151Grants(next);
    if (nextGrants > grants) {
      // The grant must arrive through an ordinary UI-playable space and while
      // the human can choose between two empty fields; otherwise the fixture
      // cannot demonstrate the human choice and this seed is skipped.
      if (detail === "None" && UI_SIMPLE_SPACES.includes(space) && readyToChoose(next)) {
        stats.foundRound = next.public.round;
        return {seed, definitions: deal.definitions, actions, atTrigger: next};
      }
      stats.grantRejected++;
      return null;
    }
    if (!sawSowSpace && next.public.round >= ABANDON_AFTER_ROUND) {
      stats.lateReveal++;
      return null;
    }
    grants = nextGrants;
    view = next;
    if (Date.now() > deadline) break;
  }
  stats.exhausted++;
  return null;
}

async function probe(api, stats, deadline) {
  for (let seed = 1; seed <= 60; seed++) {
    if (Date.now() > deadline) {
      stats.timedOut = true;
      return null;
    }
    stats.seeds++;
    const deal = await dealC151(api, seed, stats);
    if (!deal) continue;
    const found = await playProbe(api, seed, deal, stats, deadline);
    if (found) return found;
  }
  return null;
}

async function rawPost(page, path, data) {
  const response = await page.request.post(new URL(path, base).href, {data});
  const text = await response.text();
  return {ok: response.ok(), status: response.status(), text,
    view: response.ok() ? JSON.parse(text) : null};
}

// `/api/state` is the read-only GET of the authoritative view. Posting to it
// would be an unknown endpoint, so it needs its own helper.
async function getState(page) {
  const response = await page.request.get(new URL("/api/state", base).href);
  const text = await response.text();
  assert.equal(response.ok(), true, `/api/state: ${text.slice(0, 400)}`);
  return JSON.parse(text);
}

async function loadSave(page, saveText) {
  const response = await page.request.post(new URL("/api/load", base).href, {
    headers: {"content-type": "application/json"},
    data: saveText,
  });
  const text = await response.text();
  assert.equal(response.ok(), true, `/api/load: ${text.slice(0, 400)}`);
  const view = JSON.parse(text);
  await applyView(page, view);
  return view;
}

// A single-line, machine-readable diagnostic. In a one-file shard the runner
// takes it as a check annotation; in a multi-worker shard the worker prefix
// keeps it in the step log only.
function report(kind, message) {
  console.log(`::${kind}::C151 E2E ${message}`);
}

test("C151: 4-player Web grants Sow after another seat's Grain Utilization, human sows via UI, save/replay", {
  timeout: 420000,
}, async t => {
  let step = "openBrowser";
  const stats = {
    seeds: 0, harvestErrors: [], deals: 0, plays: 0, dealMiss: 0, decisions: 0, noAction: 0,
    grantRejected: 0, lateReveal: 0, exhausted: 0, foundRound: 0,
    sowUses: 0, usableSowUses: 0, dealErrors: [], playErrors: [],
  };
  try {
    const {page, errors} = await openBrowser(t, {deferLoad: true});
    const ui = client(page);

    step = "probeSeed";
    const found = await probe(ui.api, stats, Date.now() + PROBE_BUDGET_MS);
    assert.ok(found, `a 4-player seed must hand the human a usable Sow after a CPU Grain Utilization (stats=${JSON.stringify(stats)})`);

    step = "replayPrefix";
    const {seed, definitions, actions} = found;
    const trigger = actions[actions.length - 1];
    const prefix = actions.slice(0, -1);
    report("notice", `fixture seed=${seed} round=${stats.foundRound} trigger=${trigger.space}`
      + ` prefixActions=${prefix.length} probePlays=${stats.plays} sowUses=${stats.sowUses}`
      + ` usableSowUses=${stats.usableSowUses} seedsProbed=${stats.seeds}`);
    assert.equal(
      prefix.concat([trigger]).some(action => action.space === "grain_utilization"),
      false,
      "the human never uses Grain Utilization, so the grant must come from another seat",
    );

    // Replay the prefix through canonical Web requests, then perform the
    // triggering action through the Chromium UI.
    let view = await ui.api("/api/new", {
      players: PLAYERS, seed, budget: 1, card_set: {definitions},
    });
    assert.ok(view.hand.includes("C151"), "C151 is dealt by the test-only card_set");
    assert.equal(owner(view).played_cards.includes("C151"), false, "C151 starts in the hand");
    for (const action of prefix) {
      while (view.harvest) view = await finishHarvestApi(ui.api, view);
      view = await ui.api("/api/play", action);
    }
    while (view.harvest) view = await finishHarvestApi(ui.api, view);
    assert.equal(c151Grants(view), 0,
      "no Sow was granted before another seat used Grain Utilization");
    assert.equal(view.public.active_player, 0, "the replay is at the human's turn");

    step = "uiTrigger";
    await ui.reload();
    await ui.openSpace(trigger.space);
    const played = await ui.uiPost("/api/play", () => page.locator("#confirm").click());
    assert.equal(played.ok, true, played.text);
    assert.equal(played.view.decision, null,
      "C151's Sow is a human free action, not a pending decision the engine answers");
    assert.deepEqual(played.view.public, found.atTrigger.public,
      "the UI trigger reproduces the canonical replayed state exactly");
    const atTrigger = played.view;
    assert.equal(atTrigger.public.active_player, 0, "the human's turn continues after the CPU placements");
    assert.equal(c151Grants(atTrigger), 1, "C151 granted exactly one Sow action to its owner");
    assert.ok((owner(atTrigger).granted_sow_actions ?? 0) >= 1,
      "the earned Sow counter is recorded on the owner");
    assert.equal(atTrigger.public.used.includes("grain_utilization"), true,
      "Grain Utilization was used in this round");
    assert.equal(atTrigger.free_action_hints.granted_sow, true,
      "the canonical Web view offers the granted Sow to the human");
    assert.ok(atTrigger.public.workers_placed.slice(1).every(count => count > 0),
      "the other seats took their ordinary turns");
    for (let seat = 1; seat < PLAYERS; seat++) {
      assert.equal((atTrigger.public.players[seat].granted_actions || []).length, 0,
        `seat ${seat} receives no Sow grant from C151`);
    }

    const empty = emptyFieldCells(atTrigger);
    assert.equal(empty.length >= 2, true, "the human chooses between empty fields");
    const chosenCell = empty[empty.length - 1];
    const otherCell = empty[0];
    const before = owner(atTrigger);

    // Preview and commit must agree on every illegal Sow input: no planting,
    // a room cell, a crop the human does not hold, an out-of-range cell.
    step = "negativePreviewAndCommit";
    const badPlantings = [
      [],
      [{cell: 0, crop: "grain", extra: false}],
      [{cell: chosenCell, crop: "vegetable", extra: false}],
      [{cell: 99, crop: "grain", extra: false}],
    ];
    for (const plantings of badPlantings) {
      const preview = await ui.api("/api/preview", {kind: "free", action: {Sow: {plantings}}});
      assert.equal(preview.legal, false, `preview rejects plantings ${JSON.stringify(plantings)}`);
      const rejected = await rawPost(page, "/api/free", {action: {Sow: {plantings}}});
      assert.equal(rejected.ok, false, `/api/free rejects plantings ${JSON.stringify(plantings)}`);
    }
    const afterRejections = await getState(page);
    assert.deepEqual(afterRejections.public, atTrigger.public,
      "rejected Sow attempts leave the state untouched");
    assert.equal(c151Grants(afterRejections), 1,
      "the rejected attempts neither spend nor duplicate the grant");
    const badDecision = await rawPost(page, "/api/decision",
      {decision_id: 999999, action: "accept"});
    assert.equal(badDecision.ok, false, "no foreign decision can answer C151's grant");

    // Canonical save -> reload keeps the granted Sow and the whole state.
    step = "saveReloadBefore";
    const savedBefore = await ui.api("/api/save", {});
    assert.equal(typeof savedBefore.save_text, "string");
    const parsedBefore = JSON.parse(savedBefore.save_text);
    assert.ok(parsedBefore.game.log.integrity_hash,
      "the save carries the canonical integrity hash");
    const loadedBefore = await loadSave(page, savedBefore.save_text);
    assert.deepEqual(loadedBefore.public, atTrigger.public,
      "save/load restores the exact public state");
    assert.equal(loadedBefore.free_action_hints.granted_sow, true,
      "the granted Sow survives save/load");
    assert.equal(c151Grants(loadedBefore), 1, "save/load restores exactly one C151 grant");
    assert.equal(loadedBefore.public.players[0].granted_sow_actions,
      atTrigger.public.players[0].granted_sow_actions,
      "the earned Sow counter survives save/load");

    // The human chooses field and crop in the canonical Web UI.
    step = "uiGrantedSow";
    await ui.reload();
    await page.locator("#free").click();
    await page.locator("#grantedSowSubmit").waitFor({state: "visible"});
    const fieldsText = await page.locator("#fields").innerText();
    assert.ok(fieldsText.includes("C151"), "the granted-Sow panel attributes the grant to C151");
    await page.locator("#plants").fill(`${chosenCell}:小麦`);
    const plantings = [{cell: chosenCell, crop: "grain", extra: false}];
    const goodPreview = await ui.api("/api/preview", {kind: "free", action: {Sow: {plantings}}});
    assert.equal(goodPreview.legal, true, "preview accepts the human's chosen planting");

    const sowed = await ui.uiPost("/api/free", () => page.locator("#grantedSowSubmit").click());
    assert.equal(sowed.ok, true, sowed.text);
    const afterSow = sowed.view;
    const after = owner(afterSow);
    assert.equal(after.supply.grain, before.supply.grain - 1, "the Sow pays exactly one supply crop");
    for (const good of ["wood", "clay", "reed", "stone", "food", "vegetable"]) {
      assert.equal(after.supply[good], before.supply[good], `no ${good} is paid for the granted Sow`);
    }
    assert.deepEqual(after.farm[chosenCell].tile.Field, {crop: "grain", remaining: 3},
      "the human-chosen field receives grain with the standard three harvests");
    assert.deepEqual(after.farm[otherCell].tile.Field, {crop: null, remaining: 0},
      "the other empty field stays free: no automatic planting");
    assert.equal(c151Grants(afterSow), 0, "the granted Sow is consumed");
    assert.equal(after.granted_sow_actions, before.granted_sow_actions - 1,
      "the earned Sow counter drops with the spent grant");
    assert.equal(afterSow.free_action_hints.granted_sow, false, "the hint clears after committing");
    assert.deepEqual(afterSow.public.workers_placed, atTrigger.public.workers_placed,
      "the free Sow consumes no worker");
    assert.equal(afterSow.public.active_player, 0, "the human keeps the turn");
    assert.equal(afterSow.public.round, atTrigger.public.round, "the round does not advance");
    assert.ok(afterSow.legal.length > 0, "ordinary legal actions remain after the granted Sow");
    assert.equal(afterSow.public.finished, false, "the match continues before the final harvest");
    for (let seat = 1; seat < PLAYERS; seat++) {
      assert.deepEqual(afterSow.public.players[seat], atTrigger.public.players[seat],
        `the granted Sow leaves seat ${seat} untouched`);
    }

    // Save -> reload and a fresh event replay from the same seed converge on
    // the same public state, including the canonical integrity hash.
    step = "saveReloadAndReplayAfter";
    const savedAfter = await ui.api("/api/save", {});
    const parsedAfter = JSON.parse(savedAfter.save_text);
    assert.ok(parsedAfter.game.log.integrity_hash,
      "the post-Sow save carries its own canonical integrity hash");
    const loadedAfter = await loadSave(page, savedAfter.save_text);
    assert.deepEqual(loadedAfter.public, afterSow.public, "save/load restores the post-Sow state");
    assert.equal(loadedAfter.free_action_hints.granted_sow, false);

    let replay = await ui.api("/api/new", {
      players: PLAYERS, seed, budget: 1, card_set: {definitions},
    });
    for (const action of actions) {
      while (replay.harvest) replay = await finishHarvestApi(ui.api, replay);
      replay = await ui.api("/api/play", action);
    }
    while (replay.harvest) replay = await finishHarvestApi(ui.api, replay);
    assert.equal(c151Grants(replay), 1, "the fresh replay grants the same single Sow");
    replay = await ui.api("/api/free", {action: {Sow: {plantings}}});
    assert.deepEqual(replay.public, afterSow.public,
      "fresh canonical replay from the seed matches the saved/reloaded state");

    // Restore the authoritative saved state and keep playing the turn.
    step = "continuedTurn";
    const resumed = await loadSave(page, savedAfter.save_text);
    assert.deepEqual(resumed.public, afterSow.public, "reload returns the post-Sow state");
    const nextAction = plannedAction(resumed);
    assert.ok(nextAction, "an ordinary action remains legal for the human after the free Sow");
    let continued = await ui.api("/api/play",
      {space: nextAction[0], detail: nextAction[1]});
    while (continued.harvest) continued = await finishHarvestApi(ui.api, continued);
    assert.equal(continued.public.finished, false, "the 4-player match continues normally");
    assert.deepEqual(errors, []);
  } catch (error) {
    report("error", `failed at step=${step} stats=${JSON.stringify(stats)} :: ${String(error && error.message || error).slice(0, 500)}`);
    throw error;
  }
});
