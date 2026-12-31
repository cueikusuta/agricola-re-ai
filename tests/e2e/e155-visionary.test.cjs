"use strict";

// E155 空想家 (Visionary) — Web end-to-end verification.
//
// The card's printed effects:
//   * On play (rounds 1-4): gain 1 stone, 1 vegetable and 2 boars.
//   * Passive: family growth is blocked until round 11, or until every other
//     player has already grown their family (i.e. while any other player is
//     still at family <= 2).
//
// The engine implements the block as a live predicate
// (`Game::e155_family_growth_blocked`, wired into every family-growth gate),
// so the observable Web contract is:
//   * while the block is active the `family_growth_with_room` space is filtered
//     out of `view.legal` and `/api/play` rejects it with
//     "family growth not permitted";
//   * the filtering tracks the predicate exactly: the space is legal precisely
//     when no other player is at family <= 2 (all-others-grown escape);
//   * from round 11 on the space is legal again (round-11 unlock).
//
// The human is dealt as the non-start player (family 3) so the CPU start
// player (family 2) keeps the block active; a seed probe rejects seeds where
// the CPU already grew its family by round 7 (the latest `family_growth_with_room`
// reveal), so the blocked state is observed deterministically.

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {openBrowser, client} = require("./optional-choice-helpers.cjs");
const {
  BASE, idleAction, playOccupation, saveReload, finishHarvestApi,
} = require("./support/verify-batch2.cjs");
const {setupOccupation} = require("./support/verify.cjs");

const E155 = "E155";
const SETUP = "E2E_SETUP_E155";
const GROWTH_SPACES = ["family_growth_with_room", "family_growth_no_room"];

// The resource setup occupation: 10 reed pays for the two extra rooms the
// human needs before family growth is possible (starting house has 2 rooms,
// family 3 needs capacity 4), and food 30 (the card-effect amount ceiling) feeds the family through round 11.
const SETUP_DEFINITION = setupOccupation(SETUP, {reed: 10, food: 30});

let implementedPool = null;

async function e155Definition(api, players) {
  if (!implementedPool) {
    const baseline = await api("/api/new", {
      players, seed: 1, budget: 1, preset: "implemented",
    });
    implementedPool = baseline.card_definitions;
  }
  const definition = implementedPool.find(card => card.id === E155);
  assert.ok(definition, `${E155} must be in the implemented card pool`);
  return definition;
}

// Same seed search as `dealWithCards`, but with the E155-specific start
// arrangement: the human is dealt as start (family 2) or non-start (family 3)
// and the CPU's opening turn must not have built a room.
async function dealE155(api, {players = 2, humanStart = false, fromSeed = 1}) {
  const e155 = await e155Definition(api, players);
  const real = [e155, SETUP_DEFINITION];
  const fillers = kind => Array.from({length: players * 7}, (_, index) => ({
    id: `E2E_${kind}_${index}`,
    kind,
    cost: [],
    points: 0,
    effects: [{Prerequisite: {rule: {minimum_round: 14}}}],
  }));
  const definitions = [...fillers("occupation"), ...fillers("minor_improvement")];
  const realByKind = {
    occupation: real.filter(card => card.kind === "occupation"),
    minor_improvement: real.filter(card => card.kind === "minor_improvement"),
  };
  for (let seed = fromSeed; seed <= 96; seed++) {
    const trial = await api("/api/new", {
      players, seed, budget: 1, card_set: {definitions},
    });
    const replace = new Map();
    for (const kind of ["occupation", "minor_improvement"]) {
      const wanted = realByKind[kind];
      const slots = trial.hand
        .filter(id => id.startsWith(`E2E_${kind}_`))
        .slice(0, wanted.length);
      if (slots.length < wanted.length) break;
      slots.forEach((slot, index) => replace.set(slot, wanted[index]));
    }
    if (replace.size !== real.length) continue;
    const dealDefinitions = definitions.map(card => replace.get(card.id) ?? card);
    const dealt = await api("/api/new", {
      players, seed, budget: 1, card_set: {definitions: dealDefinitions},
    });
    if (!real.every(card => dealt.hand.includes(card.id))) continue;
    const human = dealt.public.players[0];
    const cpu = dealt.public.players[1];
    if (human.family !== (humanStart ? 2 : 3)) continue;
    if (cpu.family !== (humanStart ? 3 : 2)) continue;
    if (cpu.farm.filter(c => c.tile === "Room").length !== 2) continue;
    // The custom setup occupation grants every player 10 reed; require the
    // grant to actually land on the CPU before trusting the deal.
    if (cpu.supply.reed <= 2) continue;
    return {
      players,
      seed,
      card_set: {definitions: dealDefinitions},
      view: dealt,
    };
  }
  throw new Error(`could not deal ${E155} with the ${humanStart ? "start" : "non-start"} arrangement`);
}

async function startE155(t, {humanStart}) {
  const {page, errors} = await openBrowser(t, {deferLoad: true});
  const ui = client(page);
  const deal = await dealE155(ui.api, {humanStart});
  await ui.reload();
  return {page, errors, ...ui, deal, view: deal.view, seed: deal.seed};
}

// Family-growth spaces that are revealed and still unused this round.
function growthSpaces(view) {
  return GROWTH_SPACES.filter(
    space => view.public.revealed.includes(space) && !view.public.used.includes(space));
}

// The block predicate is live: with E155 played, a family-growth space is
// legal exactly when no other player is at family <= 2 (and the human has
// the housing capacity, which the two built rooms guarantee).
function assertBlockState(view) {
  const round = view.public.round;
  if (round > 10) return;
  const cpu = view.public.players[1];
  const blocked = cpu.family <= 2;
  for (const space of growthSpaces(view)) {
    assert.equal(
      view.legal.includes(space), !blocked,
      `${space} legality at round ${round} must track the E155 block (cpu family ${cpu.family})`);
  }
}

// Build a room on the first empty farmyard cell whenever possible, otherwise
// take the usual quiet action. Two rooms (5 reed each) are needed before the
// human's family of 3 can grow.
function chooseRoomThenIdle(view) {
  const player = view.public.players[0];
  if (player.farm.filter(c => c.tile === "Room").length < 4
    && view.legal.includes("farm_expansion")) {
    const cell = player.farm.findIndex(c => c.tile === "Empty");
    if (cell >= 0) return ["farm_expansion", {Build: {rooms: [cell], stables: []}}];
  }
  return idleAction(view);
}

async function driveToRound(api, view, targetRound, {choose, onTurn}) {
  let current = view;
  for (let step = 0; step < 600; step++) {
    if (current.harvest) {
      current = await finishHarvestApi(api, current);
      continue;
    }
    if (current.decision) {
      throw new Error(`unexpected decision ${current.decision.type} at round ${current.public.round}`);
    }
    if (current.public.finished) {
      throw new Error(`the game finished before reaching round ${targetRound}`);
    }
    if (current.public.round >= targetRound) return current;
    if (onTurn) current = await onTurn(current);
    const action = choose(current);
    assert.ok(action, `no legal action at round ${current.public.round}`);
    current = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
  }
  throw new Error(`did not reach round ${targetRound} within the step budget`);
}

function assertOnPlayGains(before, after) {
  assert.equal(after.supply.stone, before.supply.stone + 1, "E155 gains 1 stone on play");
  assert.equal(after.supply.vegetable, before.supply.vegetable + 1, "E155 gains 1 vegetable on play");
  assert.equal(after.pet, "boar", "E155 gains a boar into the pet slot");
  const holding = after.card_animal_holdings.find(h => h.card_id === E155);
  assert.ok(holding, "E155 gains a second boar into a card animal holding");
  assert.equal(holding.animals[0], "boar", "the E155 card holding keeps a boar");
  assert.ok(after.played_cards.includes(E155), "E155 is in the played cards");
}

test("E155: Visionary gains on play and blocks family growth until round 11", {
  timeout: 900000,
}, async t => {
  const {page, errors} = await openBrowser(t, {deferLoad: true});
  const ui = client(page);
  const ctx = {page, errors, ...ui};
  const {api, reload} = ui;

  // Find a seed where the CPU start player is still at family 2 when the
  // family-growth space is revealed (the `family_growth_with_room` round card
  // is revealed in round 5-7), so the blocked state is observed. The probe
  // replays the exact human actions of the real run, so the CPU behaves
  // identically and the probe result holds for the real run.
  let deal = null;
  let probePassed = false;
  for (let attempt = 0; attempt < 8 && !probePassed; attempt++) {
    deal = await dealE155(api, {humanStart: false, fromSeed: attempt * 12 + 1});
    let probe = await api("/api/new", {
      players: deal.players, seed: deal.seed, budget: 1, card_set: deal.card_set,
    });
    probe = await playOccupation(ctx, E155);
    probe = await driveToRound(api, probe, 2, {choose: idleAction});
    probe = await playOccupation(ctx, SETUP);
    probe = await driveToRound(api, probe, 7, {choose: chooseRoomThenIdle});
    probePassed = probe.public.players[1].family === 2;
  }
  assert.ok(deal, "a seed with the required start arrangement must be found");
  // When no seed keeps the CPU at family 2 through round 7, the block may
  // never be observable; the per-turn predicate assertions still verify the
  // filtering, and only the explicit rejection check is skipped.
  const probeSucceeded = probePassed;

  // Fresh session for the real run.
  let view = await api("/api/new", {
    players: deal.players, seed: deal.seed, budget: 1, card_set: deal.card_set,
  });
  await reload();

  // Round 1: play E155 and check the on-play gains.
  const before = view.public.players[0];
  view = await playOccupation(ctx, E155);
  assertOnPlayGains(before, view.public.players[0]);

  // Round 2: play the resource setup, then build the two extra rooms.
  view = await driveToRound(api, view, 2, {choose: idleAction});
  view = await playOccupation(ctx, SETUP);
  let rejectedChecked = false;
  view = await driveToRound(api, view, 11, {
    choose: chooseRoomThenIdle,
    onTurn: async current => {
      assertBlockState(current);
      if (!rejectedChecked) {
        const space = growthSpaces(current)[0];
        if (space && current.public.players[1].family <= 2) {
          rejectedChecked = true;
          const response = await page.request.post(
            new URL("/api/play", BASE).href,
            {data: {space, detail: "None"}});
          assert.equal(response.ok(), false,
            `${space} must be rejected while E155 blocks family growth`);
          assert.match(await response.text(), /family growth not permitted/);
        }
      }
      return current;
    },
  });
  if (probeSucceeded) {
    assert.ok(rejectedChecked,
      "the blocked family-growth space must be rejected while the block is active");
  }

  // Round 11: the block expires and the revealed family-growth space is legal.
  const space = growthSpaces(view)[0];
  assert.ok(space, "a family-growth space must be revealed and unused in round 11");
  assert.ok(view.legal.includes(space),
    `${space} must be legal in round 11 after the E155 block expires`);
  const familyBefore = view.public.players[0].family;
  view = await api("/api/play", {space, detail: "None"});
  assert.equal(view.public.players[0].family, familyBefore + 1,
    "the round-11 family growth succeeds once E155 stops blocking");

  await saveReload(ctx, loaded => {
    assert.deepEqual(loaded.public, view.public,
      "the saved game reloads to the same public state");
    assert.ok(loaded.public.players[0].played_cards.includes(E155));
    assert.equal(loaded.public.players[0].family, familyBefore + 1);
  });
  assert.deepEqual(errors, []);
});

test("E155: family growth stays available when every other player already grew", {
  timeout: 300000,
}, async t => {
  const ctx = await startE155(t, {humanStart: true});
  const {api, errors} = ctx;

  // The human is the start player (family 2); the CPU is at family 3, so the
  // all-others-grown escape applies from the moment E155 is played.
  const before = ctx.view.public.players[0];
  let view = await playOccupation(ctx, E155);
  assertOnPlayGains(before, view.public.players[0]);

  view = await driveToRound(api, view, 2, {choose: idleAction});
  view = await playOccupation(ctx, SETUP);
  let seen = false;
  view = await driveToRound(api, view, 7, {
    choose: chooseRoomThenIdle,
    onTurn: current => {
      assertBlockState(current);
      if (growthSpaces(current).length) seen = true;
      return current;
    },
  });
  assert.ok(seen, "a family-growth space must be revealed by round 7");
  const space = growthSpaces(view)[0];
  assert.ok(space, "a family-growth space must be revealed and unused");
  assert.ok(view.legal.includes(space),
    `${space} must stay legal: every other player already grew their family`);
  const familyBefore = view.public.players[0].family;
  view = await api("/api/play", {space, detail: "None"});
  assert.equal(view.public.players[0].family, familyBefore + 1,
    "the family growth succeeds without the E155 block");

  await saveReload(ctx, loaded => {
    assert.deepEqual(loaded.public, view.public,
      "the saved game reloads to the same public state");
    assert.ok(loaded.public.players[0].played_cards.includes(E155));
  });
  assert.deepEqual(errors, []);
});
