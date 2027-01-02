"use strict";

// D074 Royal Wood (Web): with the real D074 on the table, a legal minor
// build (synthetic 3-wood stand-in, as in the Rust contract) pays full
// price up front and refunds floor(3/2)=1 wood at turn end. A 1-wood
// build refunds 0. A qualifying build by the other seat refunds nothing
// to the owner. A farm-expansion build at a harvest round settles before
// harvest previews. The whole history must survive canonical
// save/load/replay byte-identically.

const assert = require("node:assert/strict");
const {test} = require("node:test");
const BASE_URL = process.env.AGRICOLA_WEB_URL || "http://127.0.0.1:8787/";
const {
  driveUntil, finishHarvest, idle, playMinor, playOccupation, richSetup,
  saveReload, start,
} = require("./support/verify-batch21.cjs");

const owner = view => view.public.players[0];
const rival = view => view.public.players[1];

function woodMinor(id, wood) {
  return {id, kind: "minor_improvement", cost: [["wood", wood]], points: 0, effects: []};
}

async function assertReplay(ctx, view, label) {
  const committedText = (await ctx.api("/api/save", {})).save_text;
  const committed = JSON.parse(committedText);
  await saveReload(ctx, loaded => assert.deepEqual(loaded.public, view.public, label));
  const replayedText = (await ctx.api("/api/save", {})).save_text;
  assert.equal(replayedText, committedText, label + ": save -> load -> replay byte-identical");
  assert.equal(
    JSON.parse(replayedText).game.log.integrity_hash,
    committed.game.log.integrity_hash,
    label + ": replay integrity hash matches",
  );
}

test("D074 Royal Wood: legal Web play, turn-end refund, other-seat negative, harvest settlement, canonical replay", {
  timeout: 600000,
}, async t => {
  // Wood-rich setup: 25 wood guarantees the full-price payments for
  // every build below and leaves the rival able to pay for stables.
  const setup = richSetup("E2E_SETUP_D074", {wood: 25});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["D074", "E2E_SETUP_D074", "D074W3", "D074W1"],
    definitions: {E2E_SETUP_D074: setup, D074W3: woodMinor("D074W3", 3), D074W1: woodMinor("D074W1", 1)},
  });
  const {api, errors, page} = ctx;

  // Resource setup occupation in the human hand, then idle to a legal
  // meeting_place turn for seat 0 holding the real D074.
  let view = await playOccupation(ctx, "E2E_SETUP_D074");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && v.hand.includes("D074") && !v.decision && !v.harvest,
    idle, 700);

  // Play the real D074 through the browser UI (cost: 1 food).
  const foodBeforeD074 = owner(view).supply.food;
  view = await playMinor(ctx, "D074");
  assert.ok(owner(view).played_cards.includes("D074"), "real D074 is in the play area");
  assert.equal(owner(view).supply.food, foodBeforeD074 - 1, "D074 costs its printed 1 food");

  // Improvement build: pay 3 wood up front, refund floor(3/2)=1 at turn end.
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && v.hand.includes("D074W3") && !v.decision && !v.harvest,
    idle, 900);
  const woodBeforeW3 = owner(view).supply.wood;
  assert.ok(woodBeforeW3 >= 3, "owner can cover the full 3-wood price up front, no discount");
  view = await playMinor(ctx, "D074W3");
  assert.ok(owner(view).played_cards.includes("D074W3"), "3-wood minor was built");
  assert.equal(owner(view).supply.wood, woodBeforeW3 - 3 + 1,
    "3 paid, floor(3/2)=1 refunded at turn end");

  // Odd wood: pay 1 wood, refund floor(1/2)=0.
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && v.hand.includes("D074W1") && !v.decision && !v.harvest,
    idle, 900);
  const woodBeforeW1 = owner(view).supply.wood;
  assert.ok(woodBeforeW1 >= 1, "owner can cover the 1-wood price");
  view = await playMinor(ctx, "D074W1");
  assert.ok(owner(view).played_cards.includes("D074W1"), "1-wood minor was built");
  assert.equal(owner(view).supply.wood, woodBeforeW1 - 1,
    "1 paid, floor(1/2)=0 refunded (odd wood)");

  // Canonical save/load/replay over the dealt history so far.
  await assertReplay(ctx, view, "D074 after improvement builds");

  // Non-qualifying ordinary turn: no refund.
  view = await driveUntil(api, view,
    v => v.legal.includes("day_laborer") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && !v.harvest,
    idle, 900);
  const woodBeforeInert = owner(view).supply.wood;
  view = await api("/api/play", {space: "day_laborer", detail: "None"});
  assert.equal(owner(view).supply.wood, woodBeforeInert, "no qualifying action: no rebate");

  // Other-seat negative: the rival's qualifying farm expansion must not
  // refund the D074 owner. Farm-expansion detail hints are only
  // projected for the human seat, so probe the rival's stable sites
  // with raw posts (an illegal probe pays nothing). The rival farm is
  // untouched while we idle it, so early empty cells stay buildable.
  let rivalView = view;
  let guard = 0;
  let rivalDone = false;
  const rawPlay = async (space, detail) => {
    const response = await page.request.post(new URL("/api/play", BASE_URL).href, {data: {space, detail}});
    const text = await response.text();
    return response.ok() ? JSON.parse(text) : null;
  };
  t.diagnostic("other-seat phase start round=" + rivalView.public.round +
    " active=" + rivalView.public.active_player + " rivalWood=" + rival(rivalView).supply.wood +
    " rivalFarm=" + JSON.stringify(rival(rivalView).farm.map(c => c.tile)));
  while (guard++ < 900 && !rivalDone) {
    if (rivalView.harvest) { rivalView = await finishHarvest(api, rivalView); continue; }
    if (rivalView.decision) throw new Error("unexpected decision in other-seat phase: " + rivalView.decision.type);
    if (rivalView.public.finished) break;
    // Probe on every rival farm-expansion turn (any wood >= 2 for one
    // stable). The detail payload shape follows the web layer's own
    // Build decoding; stable_cells is empty for CPU turns, so we try
    // every empty cell as a single stable, then adjacent pairs.
    if (rivalView.public.active_player === 1 && rivalView.legal.includes("farm_expansion") &&
        rival(rivalView).supply.wood >= 2) {
      const ownerWoodBefore = owner(rivalView).supply.wood;
      const rivalWoodBefore = rival(rivalView).supply.wood;
      const empties = rival(rivalView).farm
        .map((cell, i) => (cell.tile === "Empty" && !cell.stable ? i : -1))
        .filter(i => i >= 0);
      const candidates = [
        ...empties.slice(0, 3).map(i => [i]),
        ...empties.slice(0, 3).map((a, k) => empties.slice(k + 1, k + 3).map(b => [a, b])).flat(),
      ].filter(list => list.length > 0 && rivalWoodBefore >= 2 * list.length);
      for (const stables of candidates) {
        const after = await rawPlay("farm_expansion", {Build: {rooms: [], stables}});
        if (!after) continue;
        if (after.public.active_player === 1) continue; // rejected probe pays nothing
        assert.equal(owner(after).supply.wood, ownerWoodBefore,
          "other seat farm expansion grants the D074 owner nothing");
        assert.equal(rival(after).supply.wood, rivalWoodBefore - 2 * stables.length,
          "rival paid full wood and owns no D074, so no refund");
        rivalView = after;
        rivalDone = true;
        break;
      }
      if (rivalDone) break;
    }
    // Rival: gather wood, never build. Owner: stay inert.
    const prefer = rivalView.public.active_player === 1
      ? ["forest", "copse", "grove", "farm_expansion", "day_laborer", "fishing", "reed_bank", "clay_pit", "hollow", "grain_seeds", "resource_market"]
      : ["day_laborer", "fishing", "grain_seeds", "reed_bank", "clay_pit", "hollow", "resource_market"];
    const space = prefer.find(id => rivalView.legal.includes(id) && id !== "farm_expansion");
    assert.ok(space, "no legal action in other-seat phase");
    rivalView = await api("/api/play", {space, detail: "None"});
  }
  assert.ok(rivalDone, "rival farm-expansion turn was reached and settled");

  // Turn-end settlement before harvest: on a harvest round (7/14),
  // the owner's farm-expansion stable build must include the refund
  // already in the public state when harvest previews appear.
  let settledAtHarvest = false;
  guard = 0;
  let current = rivalView;
  while (guard++ < 1200 && !current.public.finished) {
    if (current.harvest) { current = await finishHarvest(api, current); continue; }
    if (current.decision) throw new Error("unexpected decision in harvest phase: " + current.decision.type);
    const fe = current.detail_hints?.farm_expansion;
    const isHarvestRound = [7, 14].includes(current.public.round);
    if (isHarvestRound && current.public.active_player === 0 &&
        current.legal.includes("farm_expansion") && ((fe?.stable_cells ?? []).length >= 1) &&
        owner(current).supply.wood >= 2) {
      const cell = fe.stable_cells[0];
      const woodBefore = owner(current).supply.wood;
      // One stable costs 2 wood; refund floor(2/2)=1 at turn end, which
      // precedes any harvest preview for this round.
      const after = await api("/api/play", {
        space: "farm_expansion", detail: {Build: {rooms: [], stables: [cell]}},
      });
      if (after.harvest || after.public.round !== current.public.round || after.public.round === 8 || after.public.round === 15) {
        // The turn closed (possibly straight into harvest): the rebate
        // must already be visible before harvest previews are answered.
        assert.equal(owner(after).supply.wood, woodBefore - 2 + 1,
          "stable build on harvest round: 2 paid, 1 refunded before harvest");
        settledAtHarvest = true;
        current = after;
        break;
      }
      // Turn continued (repeat placement): keep driving; the accumulator
      // settles when the turn actually closes.
      current = after;
      continue;
    }
    const action = idle(current);
    assert.ok(action, "no legal action in harvest phase");
    current = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
  }
  assert.ok(settledAtHarvest, "harvest-round farm expansion settled before harvest");

  // Final canonical replay over the full history.
  while (current.harvest) current = await finishHarvest(api, current);
  await assertReplay(ctx, current, "D074 final");
  assert.deepEqual(errors, []);
});
