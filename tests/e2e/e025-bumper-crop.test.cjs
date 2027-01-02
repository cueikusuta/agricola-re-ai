"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playMinor, saveReload, start,
} = require("./support/verify-batch24.cjs");
const {BASE, loadSaveText} = require("./support/verify-batch2.cjs");

const owner = view => view.public.players[0];
const opponent = view => view.public.players[1];
const fieldOf = cell => (cell.tile && typeof cell.tile === "object" ? cell.tile.Field : null);
const planted = p => p.farm
  .map((cell, index) => [index, fieldOf(cell)])
  .filter(([, field]) => field && field.crop && field.remaining > 0);
const sownGrain = p => planted(p).filter(([, field]) => field.crop === "grain").length;
const sownVegetable = p => planted(p).filter(([, field]) => field.crop === "vegetable").length;

// Setup occupation fixture: the printed cards are dealt normally, and this
// injected occupation only builds the legal precondition (plowed fields sown
// with grain/vegetable plus the resources to do it). It is played through the
// canonical /api/play path, exactly like the B061 fixture: a card whose
// on-play plow and sow live in one play is not listed by the Lessons hint
// filter (play_cost::on_play_sows_executable inspects the pre-play farm), so
// the fixture drives the same server action the form would send.
function setupDefinition(id, grainFields) {
  return {
    id, kind: "occupation", cost: [], points: 0,
    effects: [
      {OnPlayGain: {good: "food", amount: 30}},
      {OnPlayGain: {good: "grain", amount: 3}},
      {OnPlayGain: {good: "vegetable", amount: 2}},
      {OnPlayPlowField: {fields: 3, adjacent: false, vegetable_only: false}},
      {OnPlaySowCrop: {crop: "grain", max_fields: grainFields}},
      {OnPlaySowCrop: {crop: "vegetable", max_fields: 1}},
    ],
  };
}

async function playSetup(api, id) {
  return api("/api/play", {space: "lessons", detail: {PlayOccupation: {card_id: id}}});
}

// E025 豊作 (Bumper Crop): minor improvement, no cost, prerequisite 2 sown
// grain fields, 1 printed point. On play, immediately run the field phase of
// the harvest for the owner's farm only (no feeding, no breeding, no granted
// action, no round advance).
test("E025: Web MeetingPlace play harvests only the owner field phase", {
  timeout: 360000,
}, async t => {
  const SETUP = "E2E_SETUP_E025";
  const ctx = await start(t, {
    players: 2,
    cardIds: ["E025", SETUP],
    definitions: {[SETUP]: setupDefinition(SETUP, 2)},
  });
  const {api, errors} = ctx;
  let view = await playSetup(api, SETUP);
  assert.equal(sownGrain(owner(view)), 2, "setup sows two grain fields");
  assert.equal(sownVegetable(owner(view)), 1, "setup sows one vegetable field");

  // Reach the owner's canonical MeetingPlace turn while the sown crops still
  // stand (rounds 1-6 keep both crops above zero at one per harvest).
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && !v.harvest &&
      v.hand.includes("E025") && v.public.round <= 6,
    idle, 700);
  const before = owner(view);
  const beforeOpponent = opponent(view);
  const beforeTiles = new Map(planted(before).map(([index, field]) => [index, {...field}]));
  assert.equal([...beforeTiles.values()].filter(field => field.crop === "grain").length, 2,
    "two grain fields stand");
  assert.equal([...beforeTiles.values()].filter(field => field.crop === "vegetable").length, 1,
    "one vegetable field stands");
  // The opponent seats are driven by the server between our actions, so their
  // own supply may legitimately move. The card-specific hazard is a cross-seat
  // field harvest: no opponent standing crop may lose a token here. The full
  // byte-identical opponent farm/supply invariant is asserted at engine level
  // in src/cards/per_card/e025.rs.
  const beforeOpponentCrops = new Map(planted(beforeOpponent)
    .map(([index, field]) => [index, {crop: field.crop, remaining: field.remaining}]));
  const beforeRound = view.public.round;
  const beforeCards = view.standings.scores[0].categories.cards;

  view = await playMinor(ctx, "E025");
  const after = owner(view);
  const afterOpponent = opponent(view);
  assert.ok(after.played_cards.includes("E025"), "the card stays in the played area");
  assert.equal(after.supply.grain, before.supply.grain + 2, "two grain are harvested immediately");
  assert.equal(after.supply.vegetable, before.supply.vegetable + 1, "one vegetable is harvested immediately");
  for (const [index, field] of beforeTiles) {
    assert.equal(fieldOf(after.farm[index]).remaining, field.remaining - 1,
      `field ${index} loses exactly one crop`);
    assert.equal(fieldOf(after.farm[index]).crop, field.crop, `field ${index} keeps its crop`);
  }
  for (const [index, field] of beforeOpponentCrops) {
    const now = fieldOf(afterOpponent.farm[index]);
    assert.ok(now && now.crop === field.crop && now.remaining >= field.remaining,
      `opponent field ${index} is not harvested by E025`);
  }
  assert.equal(after.supply.food, before.supply.food, "no feeding consumes food");
  assert.equal(after.family, before.family, "no breeding grows the family");
  assert.equal(after.newborns, before.newborns, "no newborn appears");
  assert.equal(view.public.round, beforeRound, "no round advance occurs");
  assert.equal(view.standings.scores[0].categories.cards, beforeCards + 1, "printed 1 point is scored");
  assert.equal(view.decision, null, "no granted improvement action pauses");
  assert.equal(view.harvest, null, "no harvest starts");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("E025"));
    assert.equal(loaded.public.players[0].supply.grain, after.supply.grain);
    assert.equal(loaded.public.players[0].supply.vegetable, after.supply.vegetable);
  });
  const saved = (await ctx.api("/api/save", {})).save_text;
  assert.deepEqual((await loadSaveText(ctx, saved)).public, view.public, "save reload replays to the same public state");
  assert.equal((await ctx.api("/api/save", {})).save_text, saved, "save text is stable after reload");
  assert.deepEqual(errors, []);
});

test("E025: one sown grain field rejects the Web play atomically", {
  timeout: 360000,
}, async t => {
  const SETUP = "E2E_SETUP_E025_ONE";
  const ctx = await start(t, {
    players: 2,
    cardIds: ["E025", SETUP],
    definitions: {[SETUP]: setupDefinition(SETUP, 1)},
  });
  const {api, errors} = ctx;
  let view = await playSetup(api, SETUP);
  assert.equal(sownGrain(owner(view)), 1, "setup sows only one grain field");
  assert.equal(sownVegetable(owner(view)), 1, "the vegetable field does not count as a grain field");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && !v.harvest &&
      v.hand.includes("E025") && v.public.round <= 6,
    idle, 700);
  const before = owner(view);
  // The canonical play path (the same /api/play endpoint the confirm button
  // posts to) must refuse the play outright.
  const response = await ctx.page.request.post(new URL("/api/play", BASE).href, {
    data: {space: "meeting_place", detail: {PlayMinor: {card_id: "E025"}}},
  });
  assert.equal(response.ok(), false, "one sown grain field must reject the play");
  const after = owner(await (await ctx.page.request.get(new URL("/api/state", BASE).href)).json());
  assert.equal(after.supply.grain, before.supply.grain, "a rejected play yields no grain");
  assert.equal(after.supply.vegetable, before.supply.vegetable, "a rejected play yields no vegetable");
  assert.equal(after.played_cards.includes("E025"), false, "a rejected play does not enter the played area");
  assert.deepEqual(planted(after), planted(before), "a rejected play leaves the standing crops untouched");
  assert.equal(after.card_points, before.card_points, "a rejected play scores nothing");
  assert.equal(after.farm.length, before.farm.length, "a rejected play changes no farm cell");

  // The browser form must not present the illegal play either: either the
  // MeetingPlace form omits E025, or confirming it is refused by the server.
  await ctx.reload();
  await ctx.openSpace("meeting_place");
  const offered = await ctx.page.locator("#minor option").evaluateAll(
    nodes => nodes.map(node => node.value),
  );
  if (offered.includes("E025")) {
    await ctx.page.locator("#minor").selectOption("E025");
    const refused = await ctx.uiPost("/api/play", () => ctx.page.locator("#confirm").click());
    assert.equal(refused.ok, false, "the confirm button is refused by the same validation");
  }
  assert.deepEqual(errors, []);
});
