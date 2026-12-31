"use strict";

// E120 canonical-deal smoke test.  This test deliberately stops after the
// first human action: the full collection and late-round scenarios live in
// e120-external-verification.test.cjs with a controlled card set.  Here the
// important distinction is that E120 comes from the real implemented-pool
// deal, not from a custom card_set or an injected hand.

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {openBrowser, client} = require("./optional-choice-helpers.cjs");
const {playOccupation, loadSaveText} = require("./support/verify-batch2.cjs");

const CARD_ID = "E120";
const owner = view => view.public.players[0];
const deliveriesOf = (view, seat) => view.public.players[seat].round_space_deliveries ?? {};
const woodClay = view => ({wood: owner(view).supply.wood, clay: owner(view).supply.clay});

function expectedSchedule(playRound) {
  const expected = [];
  for (let offset = 1; offset <= 6; offset++) {
    const round = playRound + offset;
    if (round > 14) break;
    expected.push({round, good: offset % 2 === 1 ? "wood" : "clay"});
  }
  return expected;
}

function assertMarkers(view, expected) {
  const actual = [];
  for (const [round, entries] of Object.entries(deliveriesOf(view, 0))) {
    for (const entry of entries) {
      if (entry.card_id !== CARD_ID) continue;
      actual.push({
        round: Number(round),
        card_id: entry.card_id,
        payload: entry.payload,
      });
    }
  }
  actual.sort((a, b) => a.round - b.round);
  assert.deepEqual(actual, expected.map(entry => ({
    round: entry.round,
    card_id: CARD_ID,
    payload: {good: {good: entry.good, amount: 1}},
  })), "E120 markers retain their position and alternating payload");
  assert.deepEqual(
    Object.values(deliveriesOf(view, 1)).flat().filter(entry => entry.card_id === CARD_ID),
    [],
    "the other seat has no E120 delivery",
  );
}

async function saveText(ctx) {
  const saved = await ctx.api("/api/save", {});
  assert.equal(typeof saved.save_text, "string");
  return saved.save_text;
}

async function rejectPlay(ctx, detail) {
  const before = await saveText(ctx);
  const response = await ctx.page.request.post(new URL("/api/play", ctx.page.url()).href, {
    headers: {"content-type": "application/json"},
    data: {space: "lessons", detail},
  });
  const text = await response.text();
  assert.equal(response.ok(), false, `invalid E120 play must be rejected: ${text}`);
  assert.equal(await saveText(ctx), before, "rejected input leaves the save byte-identical");
}

test("E120: real implemented-pool deal, placement, invalid input and save/replay", {
  timeout: 300000,
}, async t => {
  const {page, errors} = await openBrowser(t, {deferLoad: true});
  const ui = client(page);
  let selected = null;

  // A new game draws the starting seat as well as the hands.  Require seat 0
  // to be first so this test can inspect the first E120 action before any CPU
  // action or unrelated card decision can enter the scenario.
  for (let seed = 1; seed <= 160; seed++) {
    const view = await ui.api("/api/new", {
      players: 2, seed, budget: 1, preset: "implemented",
    });
    if (!view.hand.includes(CARD_ID)) continue;
    if (view.public.start_player !== 0 || view.public.active_player !== 0) continue;
    if (view.public.round !== 1 || view.public.workers_placed[0] !== 0) continue;
    if (!view.legal.includes("lessons") || view.decision || view.harvest) continue;
    selected = {seed, view};
    break;
  }
  assert.ok(selected, "no implemented-pool seed deals E120 to a first-turn human hand");
  await ui.reload();

  const ctx = {page, ...ui, view: selected.view, seed: selected.seed};
  let view = selected.view;
  assert.equal(view.public.round, 1);
  assert.deepEqual(owner(view).played_cards, [], "no setup occupation is used");
  const definition = view.card_definitions.find(card => card.id === CARD_ID);
  assert.ok(definition, "the normal deal exposes the real E120 registry definition");
  assert.equal(definition.kind, "occupation");
  const absent = view.card_definitions.find(card =>
    card.kind === "occupation" && card.id !== CARD_ID && !view.hand.includes(card.id));
  assert.ok(absent, "a real occupation outside the hand is available for the negative check");

  await rejectPlay(ctx, {PlayOccupation: {card_id: absent.id}});

  const playRound = view.public.round;
  const beforePlay = woodClay(view);
  view = await playOccupation(ctx, CARD_ID);
  assert.ok(owner(view).played_cards.includes(CARD_ID), "E120 enters the played area");
  assert.equal(view.hand.includes(CARD_ID), false, "E120 leaves the hand");
  assert.equal(view.public.round, playRound, "placement does not advance the round");
  assert.deepEqual(woodClay(view), beforePlay, "placement grants no wood or clay immediately");
  assert.ok(!view.decision, "E120 needs no choice for NextN(6)");

  const expected = expectedSchedule(playRound);
  assert.equal(expected.length, 6, "an early play schedules all six future rounds");
  assert.deepEqual(expected.map(entry => entry.good),
    ["wood", "clay", "wood", "clay", "wood", "clay"]);
  assertMarkers(view, expected);

  // The physical card is no longer in hand, so replaying the same play cannot
  // schedule a second copy of the bundle.
  await rejectPlay(ctx, {PlayOccupation: {card_id: CARD_ID}});
  assertMarkers(view, expected);

  const beforeLoad = await saveText(ctx);
  const loaded = await loadSaveText(ctx, beforeLoad);
  assert.equal(await saveText(ctx), beforeLoad, "save -> load -> replay is byte-identical");
  assertMarkers(loaded, expected);
  assert.deepEqual(errors, []);
});
