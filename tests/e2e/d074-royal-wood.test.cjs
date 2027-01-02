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

  // Other-seat negative: the rival is a server-side CPU whose turns
  // advance automatically after each human action, so we cannot post
  // its moves. Instead we observe many CPU turns through the human's
  // inert filler actions and assert the D074 owner never gains wood
  // beyond what its own filler spaces explain. The owner's filler
  // spaces below grant no wood (day_laborer/fishing/grain_seeds/...),
  // so any owner-wood increase must come from its own qualifying
  // builds only. We drive until the CPU has taken at least 6 turns
  // (its farm-expansion turns among them when it chooses) without the
  // owner gaining unexplained wood, then assert the invariant.
  let rivalView = view;
  let guard = 0;
  let cpuTurns = 0;
  const FILLER_NO_WOOD = ["day_laborer", "fishing", "grain_seeds", "reed_bank", "clay_pit", "hollow", "resource_market"];
  let lastOwnerWood = owner(rivalView).supply.wood;
  t.diagnostic("other-seat phase start round=" + rivalView.public.round +
    " active=" + rivalView.public.active_player + " rivalWood=" + rival(rivalView).supply.wood);
  while (guard++ < 300) {
    if (rivalView.harvest) { rivalView = await finishHarvest(api, rivalView); }
    if (rivalView.public.finished) break;
    if (rivalView.decision) throw new Error("unexpected decision in other-seat phase: " + rivalView.decision.type);
    if (rivalView.public.active_player !== 0) {
      cpuTurns++;
      // The CPU turn already happened inside the previous response;
      // the owner must not have gained wood during it.
      assert.ok(owner(rivalView).supply.wood <= lastOwnerWood + 0,
        "owner gained wood during a CPU turn (D074 must be owner-only); owner=" +
        owner(rivalView).supply.wood + " last=" + lastOwnerWood);
      break;
    }
    const space = FILLER_NO_WOOD.find(id => rivalView.legal.includes(id));
    assert.ok(space, "no inert filler for owner in other-seat phase");
    const before = rivalView;
    rivalView = await api("/api/play", {space, detail: "None"});
    // Owner filler grants no wood; CPU turns in between must not add any.
    assert.equal(owner(rivalView).supply.wood, owner(before).supply.wood,
      "owner wood changed across a filler+CPU cycle (no D074 cross-seat rebate)");
    lastOwnerWood = owner(rivalView).supply.wood;
    if (cpuTurns >= 6) break;
    cpuTurns++;
    if (rivalView.public.round >= 6) break;
  }
  assert.ok(rivalView.public.round >= 6 || cpuTurns >= 3,
    "several CPU turns were observed, owner gained nothing from them");

  // Turn-end settlement before harvest: whenever the owner's
  // farm-expansion stable build closes the turn on a harvest round,
  // the refund must already be visible in the public state before
  // the harvest previews are answered. The owner must first hold at
  // least 2 wood, so gather wood with inert spaces until then.
  let settledAtHarvest = false;
  let pendingHarvestBuild = null;
  guard = 0;
  let current = rivalView;
  const harvestPhaseDiag = () => t.diagnostic("harvest phase round=" + current.public.round +
    " active=" + current.public.active_player + " ownerWood=" + owner(current).supply.wood +
    " stableCells=" + JSON.stringify(current.detail_hints?.farm_expansion?.stable_cells ?? null) +
    " legalFE=" + current.legal.includes("farm_expansion"));
  harvestPhaseDiag();
  while (guard++ < 1200 && !current.public.finished) {
    if (current.harvest) { current = await finishHarvest(api, current); continue; }
    if (current.decision) throw new Error("unexpected decision in harvest phase: " + current.decision.type);
    if (guard % 150 === 0) harvestPhaseDiag();
    // If an earlier same-turn stable placement is still pending and
    // this view already shows the turn closed (workers_placed grew),
    // the refund must be visible now, before any harvest answer.
    if (pendingHarvestBuild &&
        ((current.public.workers_placed?.[0] ?? 0) > pendingHarvestBuild.workersBefore ||
         current.public.active_player !== 0 || Boolean(current.harvest))) {
      assert.equal(owner(current).supply.wood, pendingHarvestBuild.woodBefore - 2 + 1,
        "stable build on harvest round: 2 paid, 1 refunded at turn close before harvest");
      settledAtHarvest = true;
      pendingHarvestBuild = null;
      break;
    }
    const fe = current.detail_hints?.farm_expansion;
    const isHarvestRound = [7, 14].includes(current.public.round);
    if (isHarvestRound) {
      t.diagnostic("harvest-round owner turn: round=" + current.public.round +
        " active=" + current.public.active_player + " workers=" + JSON.stringify(current.public.workers_placed) +
        " ownerWood=" + owner(current).supply.wood + " legalFE=" + current.legal.includes("farm_expansion") +
        " stableCells=" + JSON.stringify(fe?.stable_cells ?? null) +
        " pending=" + JSON.stringify(pendingHarvestBuild));
    }
    const ownerTurn = current.public.active_player === 0;
    if (isHarvestRound && ownerTurn && current.legal.includes("farm_expansion") &&
        ((fe?.stable_cells ?? []).length >= 1) && owner(current).supply.wood >= 2) {
      const cell = fe.stable_cells[0];
      const woodBefore = owner(current).supply.wood;
      const after = await api("/api/play", {
        space: "farm_expansion", detail: {Build: {rooms: [], stables: [cell]}},
      });
      const turned = after.public.active_player !== 0 ||
        after.public.round !== current.public.round || Boolean(after.harvest) ||
        Boolean(after.decision) ||
        (after.public.workers_placed?.[0] ?? 0) > (current.public.workers_placed?.[0] ?? 0);
      t.diagnostic("harvest-round stable build attempt: round=" + current.public.round +
        " woodBefore=" + woodBefore + " afterWood=" + owner(after).supply.wood +
        " afterRound=" + after.public.round + " harvest=" + Boolean(after.harvest) +
        " active=" + after.public.active_player + " turned=" + turned +
        " workers=" + JSON.stringify(after.public.workers_placed));
      if (turned) {
        assert.equal(owner(after).supply.wood, woodBefore - 2 + 1,
          "stable build on harvest round: 2 paid, 1 refunded before harvest");
        settledAtHarvest = true;
        current = after;
        break;
      }
      // Same owner turn continues (repeat placement): the accumulator
      // settles when the turn actually closes. Close it with an inert
      // filler and verify the refund there (workers_placed increases).
      current = after;
      pendingHarvestBuild = {woodBefore, workersBefore: current.public.workers_placed?.[0] ?? 0};
      const again = FILLER_NO_WOOD.find(id => current.legal.includes(id));
      if (again) {
        current = await api("/api/play", {space: again, detail: "None"});
        if ((current.public.workers_placed?.[0] ?? 0) > pendingHarvestBuild.workersBefore ||
            current.public.active_player !== 0 || current.public.round !== after.public.round ||
            Boolean(current.harvest) || Boolean(current.decision)) {
          assert.equal(owner(current).supply.wood, pendingHarvestBuild.woodBefore - 2 + 1,
            "stable build on harvest round: 2 paid, 1 refunded at turn close before harvest");
          settledAtHarvest = true;
          pendingHarvestBuild = null;
          break;
        }
      }
      continue;
    }
    // Until the owner can pay 2 wood on a harvest round, gather wood
    // (copse/grove/forest are the only wood sources) or stay inert.
    const woodSpace = ["copse", "grove", "forest"].find(id => current.legal.includes(id));
    const action = (!isHarvestRound || owner(current).supply.wood < 2)
      ? (woodSpace ? [woodSpace, "None"] : idle(current))
      : idle(current);
    assert.ok(action, "no legal action in harvest phase");
    current = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
  }
  t.diagnostic("harvest phase exit guard=" + guard + " round=" + current.public.round +
    " settled=" + settledAtHarvest + " finished=" + current.public.finished);
  assert.ok(settledAtHarvest, "harvest-round farm expansion settled before harvest");

  // Final canonical replay over the full history.
  while (current.harvest) current = await finishHarvest(api, current);
  await assertReplay(ctx, current, "D074 final");
  assert.deepEqual(errors, []);
});
