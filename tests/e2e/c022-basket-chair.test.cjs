"use strict";

// C022 籠椅子 (Basket Chair): "When you play this card, you may immediately move
// the first person you placed this work phase onto this card. If you do, you may
// place another person immediately."
//
// Both tests deal the real card definition through the ordinary /api/new deal,
// place the first person on an ordinary space, and play C022 from the browser UI
// on the owner's later turn of the same work phase.

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  BASE, driveUntil, pick, playMinor, playOccupation, saveReload, start, setupOccupation,
} = require("./support/verify-batch14.cjs");

// A first placement that is never MeetingPlace (a person there cannot move).
const FIRST_SPACES = [
  "grain_seeds", "clay_pit", "forest", "reed_bank", "day_laborer", "fishing",
];
const MINOR_SPACES = ["meeting_place", "major_improvement"];

function firstSpace(view) {
  const space = FIRST_SPACES.find(id => view.legal.includes(id));
  assert.ok(space, `a first-placement space is legal at round ${view.public.round}`);
  return space;
}

function minorSpace(view) {
  const space = MINOR_SPACES.find(id => view.legal.includes(id));
  assert.ok(space, `C022 can be played with a person at round ${view.public.round}`);
  return space;
}

async function readSave(ctx) {
  const saved = await ctx.api("/api/save", {});
  assert.equal(typeof saved.save_text, "string");
  return JSON.parse(saved.save_text).game;
}

async function stateView(ctx) {
  const response = await ctx.page.request.get(new URL("/api/state", BASE).href);
  assert.equal(response.ok(), true, "/api/state");
  return response.json();
}

function hostedWorkers(game, cardId) {
  return (game.public.round_placement_history?.card_hosted_workers ?? [])
    .filter(worker => worker.card_id === cardId && worker.player === 0);
}

async function expectRejected(ctx, body) {
  const response = await ctx.page.request.post(new URL("/api/decision", BASE).href, {data: body});
  assert.equal(response.ok(), false, `the answer ${JSON.stringify(body)} must be refused`);
  return response.text();
}

const c022Setup = () => setupOccupation("E2E_SETUP_C022", {reed: 5, wood: 12, food: 30, clay: 3});

test("C022: the confirmed move hosts only the first person and keeps a legal extra placement", {
  timeout: 600000,
}, async t => {
  const setup = c022Setup();
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C022", "E2E_SETUP_C022"],
    definitions: {E2E_SETUP_C022: setup},
  });
  const {api, errors} = ctx;

  // Round 1: pay for the household with the setup occupation, then build the
  // room the printed family growth needs and grow through the revealed Family
  // Growth space. Every step is an ordinary Web action.
  let view = await driveUntil(api, ctx.view,
    v => !v.decision && !v.harvest && v.public.active_player === 0 && v.legal.includes("lessons"));
  view = await playOccupation(ctx, "E2E_SETUP_C022");

  const roomCell = current => current.public.players[0].farm
    .findIndex(cell => cell.tile === "Empty" && !cell.stable);
  view = await driveUntil(api, view, current => current.public.players[0].family >= 3, current => {
    const player = current.public.players[0];
    const rooms = player.farm.filter(cell => cell.tile === "Room").length;
    const cell = roomCell(current);
    if (current.legal.includes("farm_expansion") && rooms <= player.family && cell >= 0) {
      return ["farm_expansion", {Build: {rooms: [cell], stables: []}}];
    }
    if (current.legal.includes("family_growth_with_room") && rooms > player.family) {
      return ["family_growth_with_room", "None"];
    }
    return pick(current);
  }, 900);
  assert.equal(view.public.players[0].family, 3, "the household grew through the real action space");

  // A later round: the first person of the work phase goes to an ordinary
  // space, then the owner plays C022 on a later turn of the same round.
  const grownRound = view.public.round;
  view = await driveUntil(api, view,
    v => !v.decision && !v.harvest && v.public.round > grownRound &&
      v.public.active_player === 0 && v.public.workers_placed[0] === 0 &&
      v.hand.includes("C022"),
    pick, 900);
  const round = view.public.round;
  const origin = firstSpace(view);
  view = await api("/api/play", {space: origin, detail: "None"});
  assert.equal(view.public.workers_placed[0], 1, "the first person is placed");
  view = await driveUntil(api, view,
    v => !v.decision && !v.harvest && v.public.round === round &&
      v.public.active_player === 0 && v.public.workers_placed[0] === 1);
  assert.ok(view.hand.includes("C022"), "C022 is still in the owner's hand");
  assert.equal(view.public.players[0].played_cards.includes("C022"), false);

  const playedAt = minorSpace(view);
  view = await playMinor(ctx, "C022", playedAt);
  assert.equal(view.decision?.type, "c022_first_person", "the owner is offered the move");
  assert.equal(view.decision?.source_card, "C022");
  assert.equal(view.decision?.player, 0);
  assert.equal(view.decision?.from_space, origin, "the offer names the first person's space");
  const decisionId = view.decision.decision_id;

  // A stale id and a non-boolean answer are refused and leave the offer alone.
  await expectRejected(ctx, {decision_id: decisionId + 1, confirmed: true});
  await expectRejected(ctx, {decision_id: decisionId, confirmed: "yes"});
  assert.equal((await stateView(ctx)).decision?.decision_id, decisionId);

  // The person and the round are untouched until the owner answers.
  let game = await readSave(ctx);
  assert.deepEqual(hostedWorkers(game, "C022"), []);
  assert.ok(game.public.used.includes(origin), "the first person still occupies its space");

  // Accept from the browser UI.
  view = await ctx.uiPost("/api/decision", () => ctx.page.locator("#c022Accept").click());
  assert.equal(view.decision ?? null, null, "the offer is consumed");
  assert.equal(view.public.active_player, 0, "the owner keeps the turn");
  assert.equal(view.public.workers_placed[0], 2, "only the first person moved onto the card");
  assert.ok(view.public.legal.length > 0, "the extra placement is legal");

  game = await readSave(ctx);
  assert.equal(hostedWorkers(game, "C022").length, 1, "one person is hosted on C022");
  assert.ok(!game.public.used.includes(origin), "the first person's space is vacated");
  assert.ok(!(game.public.space_occupants ?? {})[origin], "no person stays on the origin space");
  assert.ok(game.public.used.includes(playedAt), "the playing person keeps the C022 space");
  assert.ok(game.public.players[0].played_cards.includes("C022"));

  // Save → reload → replay keeps the hosted person and the open placement.
  view = await saveReload(ctx, loaded => {
    assert.equal(loaded.public.active_player, 0);
    assert.equal(loaded.public.players[0].played_cards.includes("C022"), true);
  });

  // The extra placement is an ordinary move and finishes the work phase.
  const extra = pick(view);
  assert.ok(extra, "a filler space is available for the extra person");
  view = await api("/api/play", {space: extra[0], detail: extra[1] ?? "None"});
  assert.ok(
    view.public.round > round || !!(view.harvest) || view.public.workers_placed[0] === 3,
    "the extra placement was carried out",
  );
  assert.deepEqual(errors, []);
});

test("C022: declining keeps the first person, the placement and the remaining turns", {
  timeout: 300000,
}, async t => {
  const setup = c022Setup();
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C022", "E2E_SETUP_C022"],
    definitions: {E2E_SETUP_C022: setup},
  });
  const {api, errors} = ctx;

  let view = await driveUntil(api, ctx.view,
    v => !v.decision && !v.harvest && v.public.active_player === 0 && v.legal.includes("lessons"));
  view = await playOccupation(ctx, "E2E_SETUP_C022");
  view = await driveUntil(api, view,
    v => !v.decision && !v.harvest && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && v.hand.includes("C022"),
    pick, 400);
  const round = view.public.round;
  const origin = firstSpace(view);
  view = await api("/api/play", {space: origin, detail: "None"});
  view = await driveUntil(api, view,
    v => !v.decision && !v.harvest && v.public.active_player === 0 &&
      v.public.round === round && v.public.workers_placed[0] === 1);

  view = await playMinor(ctx, "C022", minorSpace(view));
  assert.equal(view.decision?.type, "c022_first_person");
  assert.equal(view.decision?.from_space, origin);
  view = await ctx.uiPost("/api/decision", () => ctx.page.locator("#c022Decline").click());
  assert.equal(view.decision ?? null, null, "the offer is consumed");
  assert.ok(view.public.round >= round, "the decline does not disturb the round");

  const game = await readSave(ctx);
  assert.deepEqual(hostedWorkers(game, "C022"), [], "nothing is hosted on a decline");
  assert.ok(game.public.players[0].played_cards.includes("C022"));
  if (game.public.round === round) {
    assert.ok(game.public.used.includes(origin), "the first person keeps its space");
    assert.equal((game.public.space_occupants ?? {})[origin], 1);
  }
  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.players[0].played_cards.includes("C022"), true);
  });
  assert.deepEqual(errors, []);
});
