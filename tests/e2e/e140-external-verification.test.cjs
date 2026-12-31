"use strict";

// E140 荷馬車の運転手 (Carter): independent Web verification through the
// normal deal and Chromium UI. E140 is obtained from the implemented registry
// by /api/new (dealWithCards), played via the Lessons form, and every
// measured resource change comes from an ordinary /api/play UI confirmation.
// No hand, supply, accumulation, round number, or played-card ledger is
// injected. The inert filler cards keep other card effects out of the deltas.
const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  drive, owner, playOccupation, saveReload, start,
} = require("./support/verify-batch2.cjs");
const {loadSaveText} = require("./support/verify-batch2.cjs");

const MATERIAL_GOOD = {
  forest: "wood",
  copse: "wood",
  grove: "wood",
  clay_pit: "clay",
  hollow: "clay",
  reed_bank: "reed",
  western_quarry: "stone",
  eastern_quarry: "stone",
};
const MATERIAL_SPACES = Object.keys(MATERIAL_GOOD);
const BUILDING_GOODS = ["wood", "clay", "reed", "stone"];

async function fetchState(ctx) {
  return (await ctx.page.request.get(new URL("/api/state", ctx.page.url()).href)).json();
}

// Setup actions never touch an accumulation space, so the piles observed in
// the active round come only from the round refill and ordinary CPU play.
function safeAction(view) {
  for (const space of ["day_laborer", "grain_seeds", "fishing"]) {
    if (view.legal.includes(space)) return [space, "None"];
  }
  if (view.legal.includes("farmland")) {
    const cell = owner(view).farm.findIndex(entry => entry.tile === "Empty");
    if (cell >= 0) return ["farmland", {Plow: {cell}}];
  }
  return null;
}

async function advanceTo(ctx, view, predicate) {
  return drive(ctx.api, view, predicate, safeAction, 300);
}

function materialChoice(view, exclude = []) {
  return MATERIAL_SPACES.find(space =>
    !exclude.includes(space)
    && view.legal.includes(space)
    && (view.public.accumulations[space] ?? 0) > 0);
}

async function useWithUi(ctx, view, space) {
  assert.ok(view.legal.includes(space), `${space} must be legal`);
  await ctx.reload();
  const before = await fetchState(ctx);
  assert.ok(before.legal.includes(space), `${space} must still be legal after reload`);
  await ctx.openSpace(space);
  const response = await ctx.uiPost("/api/play", () => ctx.page.locator("#confirm").click());
  assert.equal(response.ok, true, response.text);
  assert.equal(response.view.decision, null, `${space} needs no decision in this fixture`);
  assert.equal(response.view.harvest, null, `${space} must not trigger a harvest here`);
  // A human action that fills the last worker slot of the round is followed by
  // the CPU's trailing placement inside the same response, which can open the
  // next round. The owner's supply delta still measures this action alone
  // (no other card or harvest moves owner resources in this fixture), and the
  // E140 window is keyed to the round of the placement in `before`.
  assert.ok(response.view.public.round === before.public.round
    || response.view.public.round === before.public.round + 1,
  "the measured step advances by at most one round");
  return {before, after: response.view};
}

function checkMaterialUse(result, space, activeWindow, label) {
  const good = MATERIAL_GOOD[space];
  const pile = result.before.public.accumulations[space];
  assert.ok(pile > 0, `${label}: ${space} must have a real accumulated pile`);
  const beforeSupply = owner(result.before).supply;
  const afterSupply = owner(result.after).supply;
  const taken = afterSupply[good] - beforeSupply[good];
  assert.equal(taken, pile, `${label}: ${space} pays its actual accumulated ${good}`);
  for (const other of BUILDING_GOODS.filter(key => key !== good)) {
    assert.equal(afterSupply[other], beforeSupply[other],
      `${label}: ${other} is unchanged by ${space}`);
  }
  const foodDelta = afterSupply.food - beforeSupply.food;
  assert.equal(foodDelta, activeWindow ? taken : 0,
    `${label}: food must ${activeWindow ? "equal" : "not include"} the ${good} taken from ${space}`);
  return {taken, foodDelta, pile};
}

function assertRound(result, expectedRound) {
  assert.equal(result.before.public.round, expectedRound,
    `the measured placement must occur in round ${expectedRound}`);
}

function cpuMaterialUse(before, after, ownSpace) {
  const fromLog = after.last_actions.find(action =>
    action.player === 1 && Object.hasOwn(MATERIAL_GOOD, action.space));
  if (fromLog) return fromLog;
  const newlyUsed = (after.public.used ?? []).find(space =>
    space !== ownSpace
    && Object.hasOwn(MATERIAL_GOOD, space)
    && !(before.public.used ?? []).includes(space));
  return newlyUsed ? {player: 1, space: newlyUsed} : null;
}

test("E140: Web UI pays one food per building resource actually taken, on every legal use in the next round only", {
  timeout: 300000,
}, async t => {
  const ctx = await start(t, {players: 2, cardIds: ["E140"]});
  const {errors} = ctx;
  let view = ctx.view;
  assert.ok(view.hand.includes("E140"), "E140 comes from the normal card-set deal");
  assert.equal(view.public.round, 1);
  assert.equal(view.public.active_player, 0);
  assert.ok(view.legal.includes("lessons"));

  const playRound = view.public.round;
  const beforePlay = await fetchState(ctx);
  view = await playOccupation(ctx, "E140");
  assert.ok(owner(view).played_cards.includes("E140"));
  assert.equal(owner(view).played_card_rounds.E140, playRound,
    "Lessons records the play round in the same transaction");
  assert.ok(owner(view).supply.food <= owner(beforePlay).supply.food,
    "playing E140 gives no food at play time (Lessons only charges its fee)");

  // R N: use a small material space. Ordinary acquisition happens, but E140
  // must stay dormant. Forest is deliberately left for the active window.
  assert.ok(view.legal.includes("clay_pit"), "Clay Pit is legal in the play round");
  let result = await useWithUi(ctx, view, "clay_pit");
  assertRound(result, playRound);
  checkMaterialUse(result, "clay_pit", false, "R N play round");
  view = result.after;

  view = await advanceTo(ctx, view,
    current => current.public.round === playRound + 1
      && current.legal.length > 0 && !current.decision && !current.harvest);
  assert.equal(view.public.round, playRound + 1);

  // First active-round use: Forest carries the multi-round refill, so the
  // pile must be > 1 and the food must equal the pile, not a flat 1 or hand stock.
  assert.ok(view.legal.includes("forest"), "Forest is legal in the active round");
  const savedBeforeFirst = await ctx.api("/api/save", {});
  result = await useWithUi(ctx, view, "forest");
  assertRound(result, playRound + 1);
  const first = checkMaterialUse(result, "forest", true, "R N+1 first use");
  assert.ok(first.taken > 1, "Forest pile must exceed 1 to prove per-resource scaling");
  const afterFirst = result.after;
  view = afterFirst;

  // Save -> reload -> identical UI replay from the pre-action save: the
  // recorded play round survives and the reward is granted exactly once.
  const loaded = await saveReload(ctx, restored => {
    assert.equal(owner(restored).played_card_rounds.E140, playRound);
    assert.deepEqual(owner(restored).supply, owner(afterFirst).supply,
      "loading a save never re-grants the E140 food");
  });
  assert.equal(loaded.public.round, afterFirst.public.round);
  assert.deepEqual(owner(loaded).played_card_rounds, owner(afterFirst).played_card_rounds);
  await loadSaveText(ctx, savedBeforeFirst.save_text);
  const replay = await useWithUi(ctx, await fetchState(ctx), "forest");
  assertRound(replay, playRound + 1);
  assert.deepEqual(owner(replay.after).supply, owner(afterFirst).supply,
    "replaying the same action from a restored save yields the identical supply");
  view = replay.after;

  // Second distinct legal use in the same active window must also fire.
  const secondSpace = materialChoice(view, ["forest"]);
  assert.ok(secondSpace, "a second material space must remain legal in the active round");
  result = await useWithUi(ctx, view, secondSpace);
  assertRound(result, playRound + 1);
  checkMaterialUse(result, secondSpace, true, "R N+1 second use");
  view = result.after;

  // R N+2: the window is closed, while the ordinary material payout continues.
  view = await advanceTo(ctx, view,
    current => current.public.round === playRound + 2
      && current.legal.length > 0 && !current.decision && !current.harvest);
  assert.equal(view.public.round, playRound + 2);
  const closedSpace = materialChoice(view);
  assert.ok(closedSpace, "a material space must remain legal after the window");
  result = await useWithUi(ctx, view, closedSpace);
  assertRound(result, playRound + 2);
  checkMaterialUse(result, closedSpace, false, "R N+2 closed window");
  await saveReload(ctx, restored => {
    assert.equal(owner(restored).played_card_rounds.E140, playRound);
    assert.deepEqual(owner(restored).supply, owner(result.after).supply);
  });
  assert.deepEqual(errors, []);
});

test("E140: Web UI grants no extra food on non-building spaces or another player's material use in the active window", {
  timeout: 300000,
}, async t => {
  const ctx = await start(t, {players: 2, cardIds: ["E140"]});
  const {errors} = ctx;
  let view = ctx.view;
  assert.ok(view.hand.includes("E140"));
  const playRound = view.public.round;

  view = await playOccupation(ctx, "E140");
  assert.equal(owner(view).played_card_rounds.E140, playRound);
  view = await advanceTo(ctx, view,
    current => current.public.round === playRound + 1
      && current.legal.length > 0 && !current.decision && !current.harvest);
  assert.equal(view.public.round, playRound + 1);

  let cpuMaterialSeen = null;
  // Fishing is a food accumulation space, not a building-resource space.
  // Its pile is paid by the space itself (2 food in round 2); E140 must not
  // add another food on top.
  assert.ok(view.legal.includes("fishing"), "Fishing is legal in the active round");
  let result = await useWithUi(ctx, view, "fishing");
  assertRound(result, playRound + 1);
  const fishingPile = result.before.public.accumulations.fishing;
  assert.ok(fishingPile > 0, "Fishing must have a real food pile");
  assert.equal(owner(result.after).supply.food - owner(result.before).supply.food,
    fishingPile, "Fishing pays only its own food pile, with no E140 bonus");
  for (const good of BUILDING_GOODS) {
    assert.equal(owner(result.after).supply[good], owner(result.before).supply[good],
      "Fishing grants no building resource");
  }
  cpuMaterialSeen = cpuMaterialUse(result.before, result.after, "fishing") ?? cpuMaterialSeen;
  view = result.after;

  // Grain Seeds grants grain, not food. Any CPU material use in this response
  // must leave the E140 owner's food completely unchanged.
  if (view.legal.includes("grain_seeds")) {
    result = await useWithUi(ctx, view, "grain_seeds");
    assertRound(result, playRound + 1);
    assert.equal(owner(result.after).supply.grain - owner(result.before).supply.grain,
      1, "Grain Seeds pays its ordinary 1 grain");
    assert.equal(owner(result.after).supply.food - owner(result.before).supply.food,
      0, "a non-building space grants no E140 food");
    cpuMaterialSeen = cpuMaterialUse(result.before, result.after, "grain_seeds") ?? cpuMaterialSeen;
    view = result.after;
  }

  assert.ok(cpuMaterialSeen,
    "condition: the other seat must use a building-resource accumulation space in the active window");
  const cpuSpace = cpuMaterialSeen.space;
  // The observed CPU use happened inside one of the responses above, each of
  // which asserted that the owner's food delta had no E140 component.
  assert.ok(Object.hasOwn(MATERIAL_GOOD, cpuSpace),
    `${cpuSpace} is a building-resource accumulation space`);
  const restored = await saveReload(ctx, loaded => {
    assert.equal(owner(loaded).played_card_rounds.E140, playRound);
    assert.deepEqual(owner(loaded).supply, owner(view).supply);
  });
  assert.equal(restored.public.round, view.public.round);
  assert.deepEqual(owner(restored).played_card_rounds, owner(view).played_card_rounds);
  assert.deepEqual(errors, []);
});
