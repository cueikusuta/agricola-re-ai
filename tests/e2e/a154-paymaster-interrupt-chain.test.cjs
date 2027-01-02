"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  BASE, finishHarvest, loadSaveText, openBrowser, readSave,
} = require("./support/verify-batch7.cjs");
const {client} = require("./optional-choice-helpers.cjs");

// Dedicated A154 preceding-other-seat-interrupt E2E proof (post #4798).
// - Keeps tests/e2e/a154-paymaster.test.cjs (pool-held pin),
//   tests/e2e/a154-paymaster-effect.test.cjs (standalone Web effect), and
//   tests/e2e/a158-culinary-artist.test.cjs untouched.
// - Exercises controlled supplemental 4-player deals where A154 stays excluded
//   from the normal implemented pool, a CPU rival holds a preceding optional
//   tail card (A159 on Fishing or C152 on Traveling Players), another CPU seat
//   triggers the space, the CPU prefix declines via its recorded
//   `pending_resolution`, and the human owner's A154 offer renders and settles
//   through the real Chromium UI with invalid-answer rejection and canonical
//   save/load replay verification.
// - Final-worker PostWorkSequence CPU-prefix -> A154 paths are additionally
//   covered in Rust Session tests (`src/web/tests/a154.rs`, merged in #4798).
const A154 = {
  id: "A154",
  kind: "occupation",
  cost: [],
  points: 0,
  effects: [{OtherPlayerInterruptCard: {kind: "a154_quartermaster"}}],
};

function makeFillers(players, occupiedSlots, occEffects, playableOccCount = 0) {
  const occCount = players * 7 - occupiedSlots;
  const minorCount = players * 7;
  const playableOccs = Array.from({length: playableOccCount}, (_, index) => ({
    id: `E2E_A154_PLAYABLE_${index}`,
    kind: "occupation",
    cost: [],
    points: 0,
    effects: [],
  }));
  const occs = Array.from({length: occCount - playableOccCount}, (_, index) => ({
    id: `E2E_A154_OCC_${index}`,
    kind: "occupation",
    cost: [],
    points: 0,
    effects: occEffects,
  }));
  const minors = Array.from({length: minorCount}, (_, index) => ({
    id: `E2E_A154_MINOR_${index}`,
    kind: "minor_improvement",
    cost: [],
    points: 0,
    effects: [{Prerequisite: {rule: {minimum_round: 14}}}],
  }));
  return [...playableOccs, ...occs, ...minors];
}

function findPrefixEvent(events, {actor, prefixSeat, prefixCardId, targetSpace}) {
  let workIndex = -1;
  for (let i = events.length - 1; i >= 0; i--) {
    const ev = events[i];
    if (ev.kind === "work" && ev.player === actor && ev.payload?.Work?.action?.space === targetSpace) {
      workIndex = i;
      break;
    }
  }
  if (workIndex < 0) return null;
  const tail = events.slice(workIndex + 1);
  const prefixEvent = tail.find(ev => {
    if (ev.kind !== "pending_resolution" || ev.player !== prefixSeat) return false;
    const pr = ev.payload?.PendingResolution;
    if (!pr || pr.from_resume !== true) return false;
    if (prefixCardId === "A159") {
      return pr.resolution?.kind === "custom"
        && pr.resolution.payload?.accept === false;
    }
    if (prefixCardId === "C152") {
      return pr.resolution?.kind === "c152_puppeteer_interrupt"
        && pr.resolution.detail === null;
    }
    return false;
  });
  if (!prefixEvent) return null;
  return {workIndex, workEvent: events[workIndex], prefixEvent};
}

const NO_DETAIL_SPACES = [
  "clay_pit", "hollow", "reed_bank", "resource_market", "meeting_place",
  "forest", "copse", "grove", "western_quarry", "eastern_quarry",
  "day_laborer", "grain_seeds", "vegetable_seeds", "fishing", "traveling_players",
];

function pickSetupAction(view, {targetSpace, preferOpenSpaces}) {
  const me = view.public.players[0];
  const minGrain = targetSpace === "traveling_players" ? 1 : 3;
  if (!me.played_cards.includes("A154")) {
    if (me.supply.grain < minGrain && view.legal.includes("grain_seeds")) {
      return {space: "grain_seeds", detail: "None"};
    }
    if (view.hand.includes("A154")) {
      if (view.legal.includes("lessons")) {
        return {space: "lessons", detail: {PlayOccupation: {card_id: "A154"}}};
      }
      if (view.legal.includes("extra_lessons") && me.supply.food >= 1) {
        return {space: "extra_lessons", detail: {PlayOccupation: {card_id: "A154"}}};
      }
    }
    if (targetSpace === "traveling_players" && view.legal.includes("fishing")) {
      return {space: "fishing", detail: "None"};
    }
    if (me.supply.food < 2 && view.legal.includes("day_laborer") && targetSpace !== "traveling_players") {
      return {space: "day_laborer", detail: "None"};
    }
  } else {
    if (me.supply.grain < (targetSpace === "traveling_players" ? 1 : 2)
      && view.legal.includes("grain_seeds")) {
      return {space: "grain_seeds", detail: "None"};
    }
    if (targetSpace === "traveling_players" && view.legal.includes("fishing")) {
      return {space: "fishing", detail: "None"};
    }
    if (me.supply.food < 2 && view.legal.includes("day_laborer") && targetSpace !== "traveling_players") {
      return {space: "day_laborer", detail: "None"};
    }
  }
  const preferred = preferOpenSpaces.find(id => view.legal.includes(id));
  if (preferred) return {space: preferred, detail: "None"};
  const plowCell = view.legal.includes("farmland")
    ? view.detail_hints?.farmland?.plow_cells?.[0]
    : undefined;
  if (typeof plowCell === "number") {
    return {space: "farmland", detail: {Plow: {cell: plowCell}}};
  }
  const fallback = NO_DETAIL_SPACES.find(id => id !== targetSpace && view.legal.includes(id))
    ?? NO_DETAIL_SPACES.find(id => view.legal.includes(id));
  assert.ok(fallback, `no safe action at round ${view.public.round}: ${JSON.stringify(view.legal)}`);
  return {space: fallback, detail: "None"};
}

async function findChainedPause(ctx, {
  prefixCard,
  occFillers,
  playableOccCount = 0,
  requirePlayableOcc = false,
  targetSpace,
  preferOpenSpaces,
  preferredSeeds = [],
  maxSeeds = 64,
}) {
  const {api, page} = ctx;
  const definitions = [A154, prefixCard, ...makeFillers(4, 2, occFillers, playableOccCount)];
  const preferredSet = new Set(preferredSeeds);
  const seeds = [
    ...preferredSeeds,
    ...Array.from({length: maxSeeds}, (_, i) => i + 1).filter(s => !preferredSet.has(s)),
  ];
  let dealsChecked = 0;
  let gamesFinished = 0;
  let nonPrefixOffers = 0;
  let prefixPlayedGames = 0;
  let prefixPlayedTargetOffers = 0;
  let lastTargetTailSample = null;

  for (const seed of seeds) {
    let view = await api("/api/new", {players: 4, seed, budget: 1, card_set: {definitions}});
    const initSave = await readSave(ctx);
    const hands = initSave.game.cards.hands;
    const ownerHasA154 = view.hand.includes("A154")
      || view.public.players[0].played_cards.includes("A154");
    const prefixSeat = [1, 2, 3].find(seat =>
      (hands[seat].includes(prefixCard.id)
        || initSave.game.public.players[seat].played_cards.includes(prefixCard.id))
      && (!requirePlayableOcc
        || hands[seat].some(id => id.startsWith("E2E_A154_PLAYABLE_"))));
    if (!ownerHasA154 || prefixSeat === undefined) continue;
    dealsChecked++;

    for (let step = 0; step < 260; step++) {
      if (view.decision) {
        assert.equal(view.decision.type, "a154_paymaster", `unexpected decision ${view.decision.type}`);
        const saveRes = await page.request.post(new URL("/api/save", BASE).href, {data: {}});
        if (saveRes.ok()) {
          const saved = await saveRes.json();
          const saveGame = JSON.parse(saved.save_text).game;
          const prefixPlayed = saveGame.public.players[prefixSeat].played_cards.includes(prefixCard.id);
          if (prefixPlayed && view.decision.space === targetSpace) {
            prefixPlayedTargetOffers++;
            let workIndex = -1;
            for (let i = saveGame.log.events.length - 1; i >= 0; i--) {
              const ev = saveGame.log.events[i];
              if (ev.kind === "work" && ev.player === view.decision.actor
                && ev.payload?.Work?.action?.space === targetSpace) {
                workIndex = i;
                break;
              }
            }
            if (workIndex >= 0) {
              lastTargetTailSample = JSON.stringify({
                seed,
                actor: view.decision.actor,
                prefixSeat,
                tail: saveGame.log.events.slice(workIndex + 1).map(ev => ({
                  kind: ev.kind,
                  player: ev.player,
                  resolution: ev.payload?.PendingResolution?.resolution,
                  from_resume: ev.payload?.PendingResolution?.from_resume,
                })),
              });
            }
          }
          const match = prefixPlayed && view.decision.space === targetSpace
            ? findPrefixEvent(saveGame.log.events, {
              actor: view.decision.actor,
              prefixSeat,
              prefixCardId: prefixCard.id,
              targetSpace,
            })
            : null;
          if (match) {
            return {
              seed,
              view,
              decision: view.decision,
              saved,
              saveGame,
              prefixSeat,
              ...match,
            };
          }
        }
        // Not the target preceding-interrupt chain (e.g. prefix card not yet
        // played/affordable, other food space, or rare final-work pause);
        // decline so the human preserves grain and continue driving.
        nonPrefixOffers++;
        view = await api("/api/decision", {
          decision_id: view.decision.decision_id,
          accept: false,
        });
        continue;
      }
      if (view.harvest) {
        view = await finishHarvest(api, view);
        continue;
      }
      if (view.public.finished) {
        if (view.public.players[prefixSeat].played_cards.includes(prefixCard.id)) {
          prefixPlayedGames++;
        }
        gamesFinished++;
        break;
      }
      const action = pickSetupAction(view, {targetSpace, preferOpenSpaces});
      view = await api("/api/play", action);
    }
  }
  assert.fail(
    `no ${prefixCard.id} -> A154 chain on ${targetSpace} found in ${seeds.length} seeds `
    + `(dealsChecked=${dealsChecked}, gamesFinished=${gamesFinished}, prefixPlayedGames=${prefixPlayedGames}, `
    + `prefixPlayedTargetOffers=${prefixPlayedTargetOffers}, nonPrefixOffers=${nonPrefixOffers}, `
    + `lastTargetTailSample=${lastTargetTailSample})`,
  );
}

async function clickChoice(page, selector, expectedBody) {
  const [req, res] = await Promise.all([
    page.waitForRequest(r => new URL(r.url()).pathname === "/api/decision" && r.method() === "POST"),
    page.waitForResponse(r => new URL(r.url()).pathname === "/api/decision" && r.request().method() === "POST"),
    page.locator(selector).click(),
  ]);
  assert.deepEqual(JSON.parse(req.postData()), expectedBody);
  const text = await res.text();
  assert.equal(res.ok(), true, `${selector}: ${text.slice(0, 400)}`);
  await page.waitForFunction(() => !busy);
  return JSON.parse(text);
}

function seatTouchedAfter(events, startIndex, seat) {
  return events.slice(startIndex).some(ev =>
    ev.player === seat || ev.kind === "harvest");
}

async function settleForSave(api, view) {
  let current = view;
  for (let step = 0; step < 12 && current.harvest; step++) {
    current = await finishHarvest(api, current);
  }
  assert.ok(!current.harvest, "harvest did not finish before saving");
  return current;
}

async function verifyChainScenario(t, {
  prefixCard,
  occFillers,
  playableOccCount = 0,
  requirePlayableOcc = false,
  targetSpace,
  preferOpenSpaces,
  preferredSeeds = [],
  maxSeeds = 128,
}) {
  const {page, errors} = await openBrowser(t, {deferLoad: true});
  const ui = client(page);
  const ctx = {page, errors, ...ui};

  const baseline = await ui.api("/api/new", {players: 4, seed: 1, budget: 1, preset: "implemented"});
  assert.equal(
    baseline.card_definitions.some(card => card.id === "A154"),
    false,
    "A154 must remain excluded from the normal 4-player implemented pool",
  );
  const livePrefixDef = baseline.card_definitions.find(card => card.id === prefixCard.id);
  assert.ok(livePrefixDef, `${prefixCard.id} must come from the live implemented pool`);

  const found = await findChainedPause(ctx, {
    prefixCard: livePrefixDef,
    occFillers,
    playableOccCount,
    requirePlayableOcc,
    targetSpace,
    preferOpenSpaces,
    preferredSeeds,
    maxSeeds,
  });
  const {decision, saved, saveGame, prefixSeat, prefixEvent, workEvent} = found;
  const actor = decision.actor;

  // Confirm the paused offer shape and that a distinct rival seat triggered
  // the space after the CPU prefix owner had already played & afforded its card.
  assert.equal(decision.type, "a154_paymaster");
  assert.equal(decision.source_card, "A154");
  assert.equal(decision.player, 0);
  assert.equal(decision.space, targetSpace);
  assert.equal(decision.grain, 1);
  assert.equal(decision.points, 1);
  assert.notEqual(actor, 0);
  assert.notEqual(actor, prefixSeat);
  assert.equal(workEvent.player, actor);
  assert.equal(prefixEvent.player, prefixSeat);
  assert.ok(saveGame.public.players[prefixSeat].played_cards.includes(prefixCard.id));
  if (prefixCard.id === "A159") {
    assert.ok(saveGame.public.players[prefixSeat].supply.wood >= 1, "CPU A159 held wood to trigger");
  } else {
    assert.ok(saveGame.public.players[prefixSeat].supply.food >= 1, "CPU C152 held food to trigger");
  }

  // Snapshot exact paused state before browser reload & decisions.
  const pauseEventsLen = saveGame.log.events.length;
  const pauseRound = found.view.public.round;
  const ownerGrain = found.view.public.players[0].supply.grain;
  const ownerPoints = found.view.public.players[0].bonus_points ?? 0;
  const actorGrain = found.view.public.players[actor].supply.grain;
  const actorFood = found.view.public.players[actor].supply.food;
  const prefixWood = found.view.public.players[prefixSeat].supply.wood;
  const prefixFood = found.view.public.players[prefixSeat].supply.food;
  const prefixPlayed = [...found.view.public.players[prefixSeat].played_cards];
  const id = decision.decision_id;

  // Real browser reload renders the Paymaster choice buttons and notice.
  await ctx.reload();
  assert.equal(await page.locator("#a154Choice_true").count(), 1, "accept button is rendered");
  assert.equal(await page.locator("#a154Choice_false").count(), 1, "decline button is rendered");
  assert.match(await page.locator("#notice").textContent(), /主計官/);

  // Reject wrong id, non-bool, extra field, and cancel without mutating state.
  for (const bad of [
    {decision_id: id + 1, accept: true},
    {decision_id: id, accept: "true"},
    {decision_id: id, accept: true, extra: 1},
    {decision_id: id, cancel: true},
  ]) {
    const res = await page.request.post(new URL("/api/decision", BASE).href, {data: bad});
    assert.equal(res.ok(), false, `invalid answer must be rejected: ${JSON.stringify(bad)}`);
  }
  const stillPausedRes = await page.request.get(new URL("/api/state", BASE).href);
  assert.equal(stillPausedRes.ok(), true);
  const stillPaused = await stillPausedRes.json();
  assert.equal(stillPaused.decision?.decision_id, id);
  assert.equal(stillPaused.public.players[0].supply.grain, ownerGrain);
  assert.equal(stillPaused.public.players[0].bonus_points ?? 0, ownerPoints);
  assert.equal(stillPaused.public.players[actor].supply.grain, actorGrain);
  assert.equal(stillPaused.public.players[prefixSeat].supply.wood, prefixWood);
  assert.equal(stillPaused.public.players[prefixSeat].supply.food, prefixFood);

  // Branch 1: Decline via the rendered browser button.
  const declined = await clickChoice(page, "#a154Choice_false", {decision_id: id, accept: false});
  // If advance_cpu() immediately opened a round-end harvest prompt, complete
  // that harvest before /api/save (the save blocker refuses saves mid-harvest).
  await settleForSave(ui.api, declined);
  const declinedSave = await readSave(ctx);
  const declineEvent = declinedSave.game.log.events[pauseEventsLen];
  assert.equal(declineEvent.kind, "pending_resolution");
  assert.equal(declineEvent.player, 0);
  assert.equal(declineEvent.payload?.PendingResolution?.resolution?.kind, "custom");
  assert.equal(declineEvent.payload?.PendingResolution?.resolution?.payload?.accept, false);
  assert.equal(declined.public.players[0].bonus_points ?? 0, ownerPoints, "decline grants no bonus point");
  const declineUnmoved = {owner: false, actor: false, prefix: false};
  if (!seatTouchedAfter(declinedSave.game.log.events, pauseEventsLen + 1, 0)
    && !declined.harvest && declined.public.round === pauseRound) {
    assert.equal(declined.public.players[0].supply.grain, ownerGrain, "decline spends no grain");
    declineUnmoved.owner = true;
  }
  if (!seatTouchedAfter(declinedSave.game.log.events, pauseEventsLen + 1, actor)
    && !declined.harvest && declined.public.round === pauseRound) {
    assert.equal(declined.public.players[actor].supply.grain, actorGrain, "actor receives no grain on decline");
    assert.equal(declined.public.players[actor].supply.food, actorFood);
    declineUnmoved.actor = true;
  }
  if (!seatTouchedAfter(declinedSave.game.log.events, pauseEventsLen + 1, prefixSeat)
    && !declined.harvest && declined.public.round === pauseRound) {
    assert.equal(declined.public.players[prefixSeat].supply.wood, prefixWood);
    assert.equal(declined.public.players[prefixSeat].supply.food, prefixFood);
    assert.deepEqual(declined.public.players[prefixSeat].played_cards, prefixPlayed);
    declineUnmoved.prefix = true;
  }

  // Restore exact saved paused state (canonical /api/load replay verifies the
  // CPU prefix resolution and live A154 cursor) and Branch 2: Accept via UI.
  const restored = await loadSaveText(ctx, saved.save_text);
  assert.equal(restored.decision?.type, "a154_paymaster");
  assert.equal(restored.decision?.decision_id, id);
  assert.equal(restored.decision?.actor, actor);
  assert.equal(restored.decision?.space, targetSpace);
  assert.equal(await page.locator("#a154Choice_true").count(), 1);
  assert.equal(await page.locator("#a154Choice_false").count(), 1);

  const accepted = await clickChoice(page, "#a154Choice_true", {decision_id: id, accept: true});
  await settleForSave(ui.api, accepted);
  const acceptedSave = await readSave(ctx);
  const acceptEvent = acceptedSave.game.log.events[pauseEventsLen];
  assert.equal(acceptEvent.kind, "pending_resolution");
  assert.equal(acceptEvent.player, 0);
  assert.equal(acceptEvent.payload?.PendingResolution?.resolution?.kind, "custom");
  assert.equal(acceptEvent.payload?.PendingResolution?.resolution?.payload?.accept, true);
  assert.equal(accepted.public.players[0].bonus_points ?? 0, ownerPoints + 1, "accept grants 1 bonus point");
  const acceptUnmoved = {owner: false, actor: false, prefix: false};
  if (!seatTouchedAfter(acceptedSave.game.log.events, pauseEventsLen + 1, 0)
    && !accepted.harvest && accepted.public.round === pauseRound) {
    assert.equal(accepted.public.players[0].supply.grain, ownerGrain - 1, "owner pays 1 grain");
    acceptUnmoved.owner = true;
  }
  if (!seatTouchedAfter(acceptedSave.game.log.events, pauseEventsLen + 1, actor)
    && !accepted.harvest && accepted.public.round === pauseRound) {
    assert.equal(accepted.public.players[actor].supply.grain, actorGrain + 1, "actor receives 1 grain");
    assert.equal(
      accepted.public.players[actor].supply.food,
      actorFood,
      "the space's food reward stays independent of A154's grain transfer",
    );
    acceptUnmoved.actor = true;
  }
  if (!seatTouchedAfter(acceptedSave.game.log.events, pauseEventsLen + 1, prefixSeat)
    && !accepted.harvest && accepted.public.round === pauseRound) {
    assert.equal(accepted.public.players[prefixSeat].supply.wood, prefixWood);
    assert.equal(accepted.public.players[prefixSeat].supply.food, prefixFood);
    assert.deepEqual(accepted.public.players[prefixSeat].played_cards, prefixPlayed);
    acceptUnmoved.prefix = true;
  }

  // Canonical save/reload replay round-trip must be byte-identical and preserve
  // the committed A154 settlement.
  const postSave = await ui.api("/api/save", {});
  const reloaded = await loadSaveText(ctx, postSave.save_text);
  const reSaved = await ui.api("/api/save", {});
  assert.equal(reSaved.save_text, postSave.save_text, "canonical save must round-trip byte-identically");
  assert.equal(reloaded.public.players[0].bonus_points ?? 0, ownerPoints + 1);
  t.diagnostic(
    `${prefixCard.id}->A154(${targetSpace}) seed=${found.seed} round=${pauseRound} `
    + `actor=${actor} prefixSeat=${prefixSeat} `
    + `declineUnmoved=${JSON.stringify(declineUnmoved)} acceptUnmoved=${JSON.stringify(acceptUnmoved)}`,
  );

  assert.deepEqual(errors, []);
}

test("A154: Fishing after preceding CPU A159 decline renders, rejects invalid answers, declines/accepts and replays", {
  timeout: 180000,
}, async t => {
  await verifyChainScenario(t, {
    prefixCard: {id: "A159"},
    occFillers: [{Prerequisite: {rule: {minimum_round: 14}}}],
    targetSpace: "fishing",
    preferOpenSpaces: ["clay_pit", "hollow", "reed_bank", "resource_market", "meeting_place", "western_quarry", "eastern_quarry"],
    // Verified passing seed from Hosted CI job 164839810700 (tried first for speed).
    preferredSeeds: [61],
  });
});

test("A154: Traveling Players after preceding CPU C152 decline renders, rejects invalid answers, declines/accepts and replays", {
  timeout: 240000,
}, async t => {
  await verifyChainScenario(t, {
    prefixCard: {id: "C152"},
    // Keep 8 playable 0-cost filler occupations so the CPU C152 owner holds a
    // playable hand occupation at fee 0 (satisfying C152 performability) while
    // limiting non-C152 seats from crowding Lessons.
    occFillers: [{Prerequisite: {rule: {minimum_round: 14}}}],
    playableOccCount: 8,
    requirePlayableOcc: true,
    targetSpace: "traveling_players",
    preferOpenSpaces: ["clay_pit", "hollow", "reed_bank", "resource_market", "meeting_place", "western_quarry", "eastern_quarry", "forest", "copse", "grove"],
    maxSeeds: 400,
  });
});
