"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  drive, owner, playOccupation, saveReload, start,
} = require("./support/verify-batch2.cjs");

// These are accumulation spaces, not the fixed Resource Market transaction or
// the food/animal spaces.  The good is the only supply changed by the ordinary
// placement of each of these spaces in this E140-only fixture.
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

// Setup actions deliberately avoid material spaces.  Thus the only material
// uses in the assertions below are the explicit Chromium actions, and their
// before/after supplies measure the card reward rather than a setup action.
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

function materialChoice(view) {
  return MATERIAL_SPACES.find(space =>
    view.legal.includes(space) && (view.public.accumulations[space] ?? 0) > 0);
}

async function advanceTo(ctx, view, predicate) {
  return drive(ctx.api, view, predicate, safeAction, 240);
}

async function useMaterialWithUi(ctx, view, space) {
  await ctx.reload();
  await ctx.openSpace(space);
  const response = await ctx.uiPost("/api/play", () => ctx.page.locator("#confirm").click());
  assert.equal(response.ok, true, response.text);
  assert.equal(response.view.decision, null, "a simple material placement needs no decision");
  return {before: view, after: response.view};
}

function assertMaterialResult(before, after, space, activeWindow) {
  const good = MATERIAL_GOOD[space];
  const pile = before.public.accumulations[space];
  assert.ok(pile > 0, `${space} must have a real accumulated pile`);
  const beforeSupply = before.public.players[0].supply;
  const afterSupply = after.public.players[0].supply;
  const taken = afterSupply[good] - beforeSupply[good];
  assert.equal(taken, pile, `${space} pays its actual accumulated ${good}`);
  const foodDelta = afterSupply.food - beforeSupply.food;
  assert.equal(
    foodDelta,
    activeWindow ? taken : 0,
    `${space} in round ${before.public.round}: food must ${activeWindow ? "equal" : "not include"} the ${good} taken`,
  );
}

test("E140: Carter pays per material taken only in the following round, through the Web UI", {
  timeout: 300000,
}, async t => {
  // dealWithCards obtains the genuine E140 definition from the implemented
  // registry and deals it through /api/new.  It does not inject a hand,
  // player, resource, or accumulation.  The other cards are inert fillers so
  // that a food delta cannot be confused with another card's effect.
  const ctx = await start(t, {players: 2, cardIds: ["E140"]});
  const {api, errors} = ctx;
  let view = ctx.view;
  assert.ok(view.hand.includes("E140"), "E140 was dealt by the normal card-set deal");
  assert.equal(view.public.round, 1);
  assert.equal(view.public.workers_placed[0], 0);
  assert.ok(view.legal.includes("lessons"), "the first human action can be Lessons");

  const playRound = view.public.round;
  view = await playOccupation(ctx, "E140");
  assert.ok(view.public.players[0].played_cards.includes("E140"));
  assert.equal(view.public.players[0].played_card_rounds.E140, playRound,
    "the play transaction records the round used by the one-round window");

  // R N: a real accumulation space is used, but the card is dormant.
  let space = materialChoice(view);
  assert.ok(space, `a material space must remain legal in the play round: ${view.legal}`);
  let result = await useMaterialWithUi(ctx, view, space);
  assertMaterialResult(result.before, result.after, space, false);
  view = result.after;

  // Reach R N+1 using only ordinary legal setup actions.  No resources or
  // rounds are edited to manufacture the window.
  view = await advanceTo(ctx, view,
    current => current.public.round === playRound + 1 && current.legal.length > 0 && !current.decision);
  assert.equal(view.public.round, playRound + 1);

  // Two separate legal uses in the active round must each pay independently.
  for (let use = 0; use < 2; use++) {
    space = materialChoice(view);
    assert.ok(space, `a material space must remain legal for active-round use ${use + 1}: ${view.legal}`);
    result = await useMaterialWithUi(ctx, view, space);
    assertMaterialResult(result.before, result.after, space, true);
    view = result.after;

    if (use === 0) {
      // Restore before the second use.  The saved play-round ledger must
      // survive, and the second use must still receive exactly one reward.
      const restored = await saveReload(ctx, loaded => {
        assert.equal(loaded.public.players[0].played_card_rounds.E140, playRound);
        assert.deepEqual(loaded.public.players[0].supply, result.after.public.players[0].supply);
      });
      view = restored;
    }
  }

  // R N+2: the window is closed, while the ordinary material acquisition
  // itself still happens.
  view = await advanceTo(ctx, view,
    current => current.public.round === playRound + 2 && current.legal.length > 0 && !current.decision);
  assert.equal(view.public.round, playRound + 2);
  space = materialChoice(view);
  assert.ok(space, `a material space must remain legal after the window: ${view.legal}`);
  result = await useMaterialWithUi(ctx, view, space);
  assertMaterialResult(result.before, result.after, space, false);

  // A final save/load checks that the closed window and the acquired supply
  // are restored without replaying the earlier reward.
  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.players[0].played_card_rounds.E140, playRound);
    assert.deepEqual(loaded.public.players[0].supply, result.after.public.players[0].supply);
  });
  assert.deepEqual(errors, []);
});
