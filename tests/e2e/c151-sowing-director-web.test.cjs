"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {applyView, base, client, openBrowser} = require("./optional-choice-helpers.cjs");
const {finishHarvestApi, owner} = require("./support/web-card-batch.cjs");

// C151 種まきの指導者 is held out of the normal CardPool (pool-held
// OtherPlayerInterruptCard), so the existing c151-sowing-director.test.cjs only
// checks that exclusion. This test uses the pre-existing test-only `card_set`
// dealing path (no new production endpoint, no state/resource/pending injection)
// to play a real 4-player Web game in which C151 is legitimately dealt, played
// from the hand, triggered by another seat's Grain Utilization, and spent by
// the human through the canonical granted-Sow UI.

const PLAYERS = 4;
const C151 = {
  id: "C151",
  kind: "occupation",
  cost: [],
  points: 0,
  effects: [{OtherPlayerInterruptCard: {kind: "c151_sow_instructor"}}],
};

// Same shape as the C151 definition registered in src/cards/band_c.rs:
// occupation, no cost, 0 points, C151SowInstructor interrupt.
function c151CardSet() {
  const definitions = [C151];
  for (const kind of ["occupation", "minor_improvement"]) {
    for (let i = 0; i < PLAYERS * 7; i++) {
      definitions.push({
        id: `E2E_C151_${kind}_${i}`,
        kind,
        cost: [],
        points: 0,
        effects: [{Prerequisite: {rule: {minimum_round: 14}}}],
      });
    }
  }
  return {definitions};
}

const c151Grants = view => (owner(view).granted_actions || [])
  .filter(action => action.kind === "sow" && action.source_card === "C151").length;

const emptyFieldCells = view => owner(view).farm
  .flatMap((cell, index) => cell.tile?.Field && cell.tile.Field.crop === null
    && cell.tile.Field.remaining === 0 ? [index] : []);

const canSowNow = view => owner(view).supply.grain >= 1 && emptyFieldCells(view).length >= 1;

// Setup actions that never consume a seed or a field, so the human keeps a
// legal Sow ready for the C151 grant. Grain Utilization is never chosen here:
// any C151 grant observed by the probe must come from a CPU seat.
function chooseProbeAction(view) {
  const {legal} = view;
  const p = owner(view);
  const empty = emptyFieldCells(view);
  if (p.supply.wood < 1 && legal.includes("forest")) return ["forest", "None"];
  if (empty.length < 2 && p.supply.wood >= 1 && legal.includes("farmland")) {
    const target = [1, 2].find(cell => p.farm[cell].tile === "Empty");
    if (target !== undefined) return ["farmland", {Plow: {cell: target}}];
  }
  if (p.supply.grain < 1 && legal.includes("grain_seeds")) return ["grain_seeds", "None"];
  const safe = [
    "day_laborer", "fishing", "forest", "copse", "grove", "hollow",
    "clay_pit", "reed_bank", "western_quarry", "eastern_quarry",
    "resource_market", "traveling_players",
  ];
  const space = safe.find(id => legal.includes(id));
  return space ? [space, "None"] : null;
}

// Find a deterministic seed whose natural CPU play uses Grain Utilization
// while the human owns C151, holds a seed, and has two empty fields. Every
// human move is an ordinary /api/play; only the seed and inert filler cards
// steer the search. Returns the exact human action prefix to replay.
async function probeSeed(api, seed, cardSet) {
  let view;
  try {
    view = await api("/api/new", {players: PLAYERS, seed, budget: 1, card_set: cardSet});
  } catch {
    return null;
  }
  if (!view.hand.includes("C151")) return null;
  const playC151 = {space: "lessons", detail: {PlayOccupation: {card_id: "C151"}}};
  try {
    view = await api("/api/play", playC151);
  } catch {
    return null;
  }
  if (!owner(view).played_cards.includes("C151")) return null;
  const actions = [playC151];
  let grants = c151Grants(view);

  for (let step = 0; step < 48 && !view.public.finished; step++) {
    if (view.harvest) {
      view = await finishHarvestApi(api, view);
      continue;
    }
    if (view.decision) return null;
    const choice = chooseProbeAction(view);
    if (!choice) return null;
    const [space, detail] = choice;
    let next;
    try {
      next = await api("/api/play", {space, detail});
    } catch {
      return null;
    }
    const nextGrants = c151Grants(next);
    // C151 only grants on another player's Grain Utilization use. Require the
    // first grant to arrive at a moment where the human can choose a field and
    // crop through the Web UI, and where the triggering human action is a
    // simple space placement (no extra detail editor needed for UI replay).
    if (nextGrants > grants) {
      if (detail === "None" && nextGrants === 1
        && next.public.used.includes("grain_utilization")
        && canSowNow(next) && emptyFieldCells(next).length >= 2
        && next.public.active_player === 0 && !next.decision && !next.harvest) {
        actions.push({space, detail});
        return {seed, actions, viewAtTrigger: next};
      }
      return null;
    }
    // Negative invariant: no C151 grant from non-Grain-Utilization play.
    if (nextGrants !== grants) return null;
    grants = nextGrants;
    view = next;
    actions.push({space, detail});
  }
  return null;
}

async function rawPost(page, path, data) {
  const response = await page.request.post(new URL(path, base).href, {data});
  const text = await response.text();
  return {ok: response.ok(), status: response.status(), text,
    view: response.ok() ? JSON.parse(text) : null};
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

test("C151: 4-player Web grants Sow after another seat's Grain Utilization, human sows via UI, save/replay", {
  timeout: 300000,
}, async t => {
  let step = "openBrowser";
  try {
  const {page, errors} = await openBrowser(t, {deferLoad: true});
  const ui = client(page);
  const cardSet = c151CardSet();
  step = "probeSeed";
  let found = null;
  for (let seed = 1; seed <= 80 && !found; seed++) {
    found = await probeSeed(ui.api, seed, cardSet);
  }
  assert.ok(found, "a deterministic 4-player seed must produce a CPU Grain Utilization use after C151 is played");

  step = "replayPrefix";
  const {seed, actions} = found;
  const trigger = actions[actions.length - 1];
  const prefix = actions.slice(0, -1);

  // Replay the prefix through canonical Web requests, then perform the
  // triggering human action through the Chromium UI.
  const dealt = await ui.api("/api/new", {players: PLAYERS, seed, budget: 1, card_set: cardSet});
  assert.ok(dealt.hand.includes("C151"), "C151 is dealt by the test-only card_set");
  await ui.reload();
  assert.equal(dealt.public.players[0].played_cards.includes("C151"), false);
  let view = dealt;
  for (const action of prefix) {
    while (view.harvest) view = await finishHarvestApi(ui.api, view);
    view = await ui.api("/api/play", action);
  }
  while (view.harvest) view = await finishHarvestApi(ui.api, view);
  assert.equal(c151Grants(view), 0,
    "no C151 Sow was granted before another seat's Grain Utilization");

  step = "uiTrigger";
  await ui.reload();
  await ui.openSpace(trigger.space);
  const played = await ui.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  const atTrigger = played.view;
  assert.equal(atTrigger.decision, null, "C151's free Sow is a human free action, not a pending decision");
  assert.equal(atTrigger.public.active_player, 0, "the human's turn resumes after the CPU placements");
  assert.equal(c151Grants(atTrigger), 1, "C151 granted exactly one Sow action to its owner");
  assert.ok((owner(atTrigger).granted_sow_actions ?? 0) >= 1, "the earned Sow count is recorded");
  assert.equal(atTrigger.public.used.includes("grain_utilization"), true,
    "the trigger space was used in this round");
  assert.equal(atTrigger.free_action_hints.granted_sow, true,
    "the canonical Web view offers the granted Sow to the human");
  assert.ok(atTrigger.public.workers_placed.slice(1).every(count => count > 0),
    "the other seats took their ordinary turns");

  const before = owner(atTrigger);
  const empty = emptyFieldCells(atTrigger);
  assert.equal(empty.length >= 2, true);
  const chosenCell = empty[empty.length - 1];
  const otherCell = empty[0];

  // Preview and commit must agree on illegal Sow input (no planting, room
  // cell, crop not in supply, out-of-range cell).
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
  // No answerable pending decision exists for another seat to hijack.
  const badDecision = await rawPost(page, "/api/decision",
    {decision_id: 999999, action: "accept"});
  assert.equal(badDecision.ok, false, "no foreign decision can answer C151's grant");

  // Canonical save -> reload -> replay preserves the granted Sow and state.
  step = "saveReloadBefore";
  const savedBefore = await ui.api("/api/save", {});
  assert.equal(typeof savedBefore.save_text, "string");
  const parsedBefore = JSON.parse(savedBefore.save_text);
  assert.ok(parsedBefore.game.log.integrity_hash, "the save carries the canonical integrity hash");
  const loadedBefore = await loadSave(page, savedBefore.save_text);
  assert.deepEqual(loadedBefore.public, atTrigger.public, "save/load restores exact public state");
  assert.equal(loadedBefore.free_action_hints.granted_sow, true);
  assert.equal(c151Grants(loadedBefore), 1);

  // Human uses the canonical Web UI to choose the field and crop.
  step = "uiGrantedSow";
  await ui.reload();
  await page.locator("#free").click();
  await page.locator("#grantedSowSubmit").waitFor({state: "visible"});
  const fieldsText = await page.locator("#fields").innerText();
  assert.ok(fieldsText.includes("C151"), "the granted-Sow panel attributes the grant to C151");
  await page.locator("#plants").fill(`${chosenCell}:小麦`);
  const goodPreview = await ui.api("/api/preview", {
    kind: "free",
    action: {Sow: {plantings: [{cell: chosenCell, crop: "grain", extra: false}]}},
  });
  assert.equal(goodPreview.legal, true, "preview accepts the human's chosen planting");

  const sowed = await ui.uiPost("/api/free", () => page.locator("#grantedSowSubmit").click());
  assert.equal(sowed.ok, true, sowed.text);
  const afterSow = sowed.view;
  const after = owner(afterSow);
  assert.equal(after.supply.grain, before.supply.grain - 1, "sowing pays exactly 1 grain");
  for (const good of ["wood", "clay", "reed", "stone", "food", "vegetable"]) {
    assert.equal(after.supply[good], before.supply[good], `no ${good} cost for the granted Sow`);
  }
  assert.deepEqual(after.farm[chosenCell].tile.Field, {crop: "grain", remaining: 3},
    "the human-chosen field receives grain");
  assert.deepEqual(after.farm[otherCell].tile.Field, {crop: null, remaining: 0},
    "the other empty field stays available");
  assert.equal(c151Grants(afterSow), 0, "the granted Sow is consumed");
  assert.equal(after.granted_sow_actions ?? 0, (before.granted_sow_actions ?? 1) - 1,
    "the earned Sow count decreases by one");
  assert.equal(afterSow.free_action_hints.granted_sow, false, "the hint clears after committing");
  assert.deepEqual(afterSow.public.workers_placed, atTrigger.public.workers_placed,
    "the free Sow consumes no worker");
  assert.equal(afterSow.public.active_player, 0, "the human keeps the turn");
  assert.equal(afterSow.public.round, atTrigger.public.round, "the round does not advance");
  assert.ok(afterSow.legal.length > 0, "ordinary legal actions remain after the granted Sow");
  for (let seat = 1; seat < PLAYERS; seat++) {
    assert.deepEqual(afterSow.public.players[seat], atTrigger.public.players[seat],
      `the granted Sow leaves seat ${seat} untouched`);
  }

  // Save -> reload -> fresh event replay from the same seed must converge to
  // the exact same public state (including the canonical integrity hash).
  step = "saveReloadAndReplayAfter";
  const savedAfter = await ui.api("/api/save", {});
  const parsedAfter = JSON.parse(savedAfter.save_text);
  assert.ok(parsedAfter.game.log.integrity_hash);
  const loadedAfter = await loadSave(page, savedAfter.save_text);
  assert.deepEqual(loadedAfter.public, afterSow.public);
  assert.equal(loadedAfter.free_action_hints.granted_sow, false);

  let replay = await ui.api("/api/new", {players: PLAYERS, seed, budget: 1, card_set: cardSet});
  for (const action of actions) {
    while (replay.harvest) replay = await finishHarvestApi(ui.api, replay);
    replay = await ui.api("/api/play", action);
  }
  while (replay.harvest) replay = await finishHarvestApi(ui.api, replay);
  replay = await ui.api("/api/free", {
    action: {Sow: {plantings: [{cell: chosenCell, crop: "grain", extra: false}]}},
  });
  assert.deepEqual(replay.public, afterSow.public,
    "fresh canonical replay from the seed matches the saved/reloaded state");

  // Restore the authoritative saved state and continue the ordinary turn.
  step = "continuedTurn";
  await loadSave(page, savedAfter.save_text);
  const nextSpace = ["day_laborer", "fishing", "forest", "clay_pit"]
    .find(id => afterSow.legal.includes(id));
  assert.ok(nextSpace, "a normal action space remains legal after the free Sow");
  let continued = await ui.api("/api/play", {space: nextSpace, detail: "None"});
  while (continued.harvest) continued = await finishHarvestApi(ui.api, continued);
  assert.equal(continued.public.finished, false, "the 4-player match continues normally");
  assert.deepEqual(errors, []);
  } catch (error) {
    console.log("::error::C151 E2E failed at step=" + step
      + " :: " + String(error && error.message || error).slice(0, 600));
    throw error;
  }
});
