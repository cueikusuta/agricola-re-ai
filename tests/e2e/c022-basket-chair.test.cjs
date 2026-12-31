"use strict";

// C022 籠椅子 (Basket Chair): "When you play this card, you may immediately move
// the first person you placed this work phase onto this card. If you do, you may
// place another person immediately."
//
// Both scenarios deal the real card through the ordinary /api/new deal, put the
// first person of the work phase on an ordinary space, and play C022 from the
// browser UI on the owner's later turn of the same work phase.

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveQuiet, playMinor, playOccupation, pick, readGame, saveReload, setupOccupation, start,
} = require("./support/verify-batch14.cjs");

// The first placement of the work phase must never be the Meeting Place: a
// person standing there cannot be moved by the card.
const FIRST_SPACES = [
  "grain_seeds", "clay_pit", "forest", "reed_bank", "day_laborer", "fishing",
];
const MINOR_SPACES = ["meeting_place", "major_improvement"];
const HARVEST_ROUNDS = [4, 7, 9, 11, 13];
const SETUP_ID = "E2E_SETUP_C022";

// Temporary probe: node prints a failing test's output, and GitHub renders
// these lines as check-run annotations, the only failure channel available to
// an offline verification run.
function probe(label) {
  console.log(`::error::C022 E2E probe ${label}`);
}

const rooms = player => player.farm.filter(cell => cell.tile === "Room").length;

const hostedWorkers = game => (game.public.round_placement_history?.card_hosted_workers ?? [])
  .filter(worker => worker.card_id === "C022" && worker.player === 0);

// One extra room plus the printed Family Growth space raise the household to
// three, which is what makes the immediate extra person observable: with two
// persons the moved person's slot is re-used by the card and no turn is free.
async function growToThree(ctx, view) {
  let current = view;
  for (let guard = 0; guard < 3 && rooms(current.public.players[0]) < 3; guard++) {
    current = await driveQuiet(ctx, current,
      v => v.public.active_player === 0 && !v.decision && !v.harvest &&
        v.public.workers_placed[0] < v.public.work_quota[0] &&
        v.legal.includes("farm_expansion") &&
        (v.detail_hints?.farm_expansion?.room_cells ?? []).length > 0, 900);
    const roomCell = current.detail_hints.farm_expansion.room_cells[0];
    current = await ctx.api("/api/play", {
      space: "farm_expansion",
      detail: {Build: {rooms: [roomCell], stables: []}},
    });
  }
  assert.ok(rooms(current.public.players[0]) >= 3, "the house has a third room");
  current = await driveQuiet(ctx, current,
    v => v.public.active_player === 0 && !v.decision && !v.harvest &&
      v.public.workers_placed[0] < v.public.work_quota[0] &&
      v.legal.includes("family_growth_with_room"), 1200);
  const familyBefore = current.public.players[0].family;
  current = await ctx.api("/api/play", {space: "family_growth_with_room", detail: "None"});
  assert.equal(current.public.players[0].family, familyBefore + 1,
    "the household grew through the printed Family Growth space");
  return current;
}

// Put the first person of a work phase on an ordinary space, then play C022
// with a later person of the same round and return the opened offer.
async function openOffer(ctx, view) {
  let current = await driveQuiet(ctx, view,
    v => v.public.round >= 2 && !HARVEST_ROUNDS.includes(v.public.round) &&
      v.public.active_player === 0 && !v.decision && !v.harvest &&
      v.public.workers_placed[0] === 0 && v.hand.includes("C022") &&
      MINOR_SPACES.some(id => v.legal.includes(id)));
  const round = current.public.round;
  const origin = FIRST_SPACES.find(id => current.legal.includes(id));
  assert.ok(origin, `a first-placement space is free at round ${round}`);
  current = await ctx.api("/api/play", {space: origin, detail: "None"});
  assert.equal(current.public.workers_placed[0], 1, "the first person is placed");
  probe("first-placement");
  current = await driveQuiet(ctx, current,
    v => v.public.round === round && v.public.active_player === 0 &&
      !v.decision && !v.harvest && v.public.workers_placed[0] === 1 &&
      v.hand.includes("C022"));
  const space = MINOR_SPACES.find(id => current.legal.includes(id));
  assert.ok(space, `C022 can be played with a later person at round ${round}`);
  assert.ok(current.public.used.includes(origin),
    "the first person still occupies its space before the answer");
  current = await playMinor(ctx, "C022", space);
  probe("offer");
  assert.equal(current.decision?.type, "c022_first_person", "the owner is offered the move");
  assert.equal(current.decision?.source_card, "C022");
  assert.equal(current.decision?.player, 0);
  assert.equal(current.decision?.from_space, origin,
    "the offer names the first person's space");
  return {view: current, round, origin, space};
}

test("C022: the confirmed move hosts the first person and frees an immediate placement", {
  timeout: 900000,
}, async t => {
  const setup = setupOccupation(SETUP_ID, {food: 25, wood: 20, reed: 8, clay: 4});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C022", SETUP_ID],
    definitions: {[SETUP_ID]: setup},
  });
  const {api, errors} = ctx;

  let view = await playOccupation(ctx, SETUP_ID);
  view = await growToThree(ctx, view);
  probe("grown");

  const opened = await openOffer(ctx, view);
  const {origin, space} = opened;
  view = opened.view;

  const answered = await ctx.uiPost("/api/decision",
    () => ctx.page.locator("#c022Accept").click());
  assert.equal(answered.ok, true, answered.text);
  view = answered.view;
  probe("accepted");
  assert.equal(view.decision ?? null, null, "the offer is consumed");
  assert.equal(view.public.active_player, 0, "the owner keeps the turn");
  assert.equal(view.public.workers_placed[0], 2, "only the first person moved onto the card");
  assert.ok(view.legal.length > 0, "the immediate placement is legal");

  const game = await readGame(ctx);
  assert.equal(hostedWorkers(game).length, 1, "one person is hosted on C022");
  assert.ok(!game.public.used.includes(origin), "the first person's space is vacated");
  assert.ok(!(game.public.space_occupants ?? {})[origin], "no person stays on that space");
  assert.ok(game.public.used.includes(space), "the playing person keeps the C022 space");
  assert.ok(game.public.players[0].played_cards.includes("C022"));
  probe("saved-state");

  const action = pick(view);
  assert.ok(action, "a filler placement is available for the immediate person");
  const roundBefore = view.public.round;
  const supplyBefore = JSON.stringify(view.public.players[0].supply);
  view = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
  assert.ok(view.public.round > roundBefore ||
    JSON.stringify(view.public.players[0].supply) !== supplyBefore,
  "the immediate placement was carried out");
  probe("extra-placement");

  view = await saveReload(ctx, loaded => {
    assert.equal(loaded.public.players[0].played_cards.includes("C022"), true);
  });
  assert.ok(view.public.players[0].played_cards.includes("C022"));
  assert.deepEqual(errors, []);
});

test("C022: a decline keeps the first person, the space and the remaining turns", {
  timeout: 900000,
}, async t => {
  const setup = setupOccupation(SETUP_ID, {food: 25, wood: 20, reed: 8, clay: 4});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C022", SETUP_ID],
    definitions: {[SETUP_ID]: setup},
  });
  const {api, errors} = ctx;

  let view = await playOccupation(ctx, SETUP_ID);
  view = await growToThree(ctx, view);
  probe("grown");

  const opened = await openOffer(ctx, view);
  const {origin} = opened;
  view = opened.view;

  const answered = await ctx.uiPost("/api/decision",
    () => ctx.page.locator("#c022Decline").click());
  assert.equal(answered.ok, true, answered.text);
  view = answered.view;
  probe("declined");
  assert.equal(view.decision ?? null, null, "the offer is consumed");
  assert.equal(view.public.round, opened.round, "the decline does not end the round early");
  assert.equal(view.public.active_player, 0, "the owner keeps the remaining turn");
  assert.equal(view.public.workers_placed[0], 2, "no person was moved onto the card");
  assert.ok(view.legal.length > 0, "the remaining placement is still legal");

  const game = await readGame(ctx);
  assert.deepEqual(hostedWorkers(game), [], "nothing is hosted on a decline");
  assert.ok(game.public.used.includes(origin), "the first person keeps its space");
  assert.equal((game.public.space_occupants ?? {})[origin], 1,
    "exactly the first person stands there");
  assert.ok(game.public.players[0].played_cards.includes("C022"));
  probe("declined-state");

  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.players[0].played_cards.includes("C022"), true);
    assert.equal(loaded.public.workers_placed[0], 2);
  });
  assert.deepEqual(errors, []);
});
