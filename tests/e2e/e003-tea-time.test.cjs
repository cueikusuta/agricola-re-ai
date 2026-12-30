"use strict";

// E003 — ティータイム / Tea Time (deck E, minor improvement)
//
// Printed text: cost 1 food, prerequisite worker on Grain Utilization, 0 points.
// Immediately return your person from the Grain Utilization action space home;
// you may place that person again this round. Do not place this card in front
// of you; put it into the left neighbor's hand.
//
// Note (P3): several Rust comments/test names label E003 as "脱穀棒 (Flail)"
// (which is actually C026). This test uses the real registry definition of E003.

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  BASE, finishHarvest, playMinor, playOccupation, readSave, saveReload, setupOccupation, start,
} = require("./support/verify-batch7.cjs");

const PLAY_SPACES = ["meeting_place", "major_improvement"];
const QUIET_NON_FOOD = [
  "forest", "clay_pit", "reed_bank", "grove", "hollow", "copse",
  "resource_market", "grain_seeds", "farmland", "meeting_place",
];
const QUIET_ALLOW_FOOD = [
  "day_laborer", "fishing", "forest", "clay_pit", "reed_bank", "grove",
  "hollow", "copse", "resource_market", "grain_seeds",
];
const REPLAY_SPACES = [
  "fishing", "day_laborer", "forest", "clay_pit", "reed_bank",
  "grove", "hollow", "copse", "resource_market", "grain_seeds",
];

function emptyFieldCells(player) {
  return player.farm
    .map((cell, index) => ({cell, index}))
    .filter(({cell}) => cell.tile && typeof cell.tile === "object" &&
      cell.tile.Field && cell.tile.Field.crop === null && cell.tile.Field.remaining === 0)
    .map(({index}) => index);
}

async function rawPlay(ctx, space, detail) {
  return ctx.page.request.post(new URL("/api/play", BASE).href, {
    data: {space, detail},
  });
}

async function assertRejectedAtomically(ctx, view, space) {
  const hinted = view.detail_hints?.[space]?.minors ?? [];
  assert.equal(hinted.includes("E003"), false, `E003 must not be hinted legal on ${space}`);
  const before = (await ctx.api("/api/save", {})).save_text;
  const response = await rawPlay(ctx, space, {PlayMinor: {card_id: "E003"}});
  assert.equal(response.ok(), false, `E003 play on ${space} must be rejected`);
  const after = (await ctx.api("/api/save", {})).save_text;
  assert.equal(after, before, "rejected E003 play must leave game state byte-identical");
}

async function sowOneGrainViaUi(ctx, fieldCell) {
  await ctx.reload();
  await ctx.openSpace("grain_utilization");
  await ctx.page.locator("#plants").fill(`${fieldCell}:小麦`);
  const played = await ctx.uiPost("/api/play", () => ctx.page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  return played.view;
}

async function stepQuiet(ctx, view, candidates, avoid = []) {
  const space = candidates.find(id => !avoid.includes(id) && view.legal.includes(id));
  if (space === "farmland") {
    const cell = view.detail_hints?.farmland?.plow_cells?.[0];
    if (Number.isInteger(cell)) {
      return ctx.api("/api/play", {space, detail: {Plow: {cell}}});
    }
  }
  assert.ok(space, `no quiet legal action at round ${view.public.round}`);
  return ctx.api("/api/play", {space, detail: "None"});
}

test("E003: Tea Time returns Grain Utilization worker, allows same-round re-placement, passes left (2p)", {
  timeout: 240000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_E003", {grain: 3}, [
    {OnPlayPlowField: {fields: 2, adjacent: false, vegetable_only: false}},
  ]);
  const ctx = await start(t, {
    players: 2,
    cardIds: ["E003", "E2E_SETUP_E003"],
    definitions: {E2E_SETUP_E003: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_E003");
  let playedE003 = false;
  let roundPlayed = 0;
  let foodBefore = 0;
  let playSpace = "";

  for (let step = 0; step < 300; step++) {
    if (view.harvest) {
      view = await finishHarvest(api, view);
      continue;
    }
    assert.equal(view.decision, null, `unexpected decision ${view.decision?.type}`);
    assert.equal(view.public.finished, false, "game finished before playing E003");

    const me = view.public.players[0];
    const openPlaySpaces = PLAY_SPACES.filter(space => view.legal.includes(space));
    const fields = emptyFieldCells(me);

    // Guarantee a surviving play space after the single CPU turn in 2p by
    // sowing on Grain Utilization only when both play spaces are still legal.
    if (view.public.workers_placed[0] === 0 &&
      view.legal.includes("grain_utilization") &&
      openPlaySpaces.length === 2 &&
      fields.length > 0 &&
      me.supply.grain >= 1 &&
      me.supply.food >= 1) {
      view = await sowOneGrainViaUi(ctx, fields[0]);
      assert.equal(view.public.used_by_player[0].includes("grain_utilization"), true,
        "P0 must occupy Grain Utilization after sowing");
      if (view.harvest) {
        view = await finishHarvest(api, view);
        continue;
      }
      playSpace = PLAY_SPACES.find(space => view.legal.includes(space));
      assert.ok(playSpace, "at least one minor-play space must survive one CPU turn");
      assert.equal(view.public.used_by_player[0].includes("grain_utilization"), true);
      assert.equal(view.detail_hints[playSpace].minors.includes("E003"), true,
        `E003 must be offered on ${playSpace} when P0 occupies Grain Utilization`);

      roundPlayed = view.public.round;
      foodBefore = view.public.players[0].supply.food;
      const placedBefore = view.public.workers_placed[0];
      assert.equal(placedBefore, 1, "one worker placed on Grain Utilization before E003");

      view = await playMinor(ctx, "E003", playSpace);
      playedE003 = true;

      // E003 returned the Grain Utilization worker and placed the current
      // worker on playSpace, so workers_placed[0] stays 1 in the same round.
      assert.equal(view.public.round, roundPlayed, "round must not end while returned worker remains");
      assert.equal(view.public.active_player, 0, "P0 gets another turn in the same round");
      assert.equal(view.public.workers_placed[0], placedBefore,
        "returning one worker leaves P0 placed count unchanged");
      assert.equal(view.public.used_by_player[0].includes("grain_utilization"), false,
        "Grain Utilization is no longer occupied by P0");
      assert.equal(view.public.players[0].supply.food, foodBefore - 1, "E003 costs 1 food");
      assert.equal(view.public.players[0].played_cards.includes("E003"), false,
        "E003 is not kept in front of P0");
      assert.equal(view.hand.includes("E003"), false, "E003 leaves P0's hand");

      const save = await readSave(ctx);
      assert.equal(save.game.cards.hands[0].includes("E003"), false);
      assert.equal(save.game.cards.hands[1].includes("E003"), true,
        "E003 passes to left neighbor's hand (seat 1)");
      const retrieved = save.game.public.round_placement_history.records.find(r =>
        r.player === 0 && r.space === "grain_utilization");
      assert.ok(retrieved, "round placement history retains the Grain Utilization placement");
      assert.equal(retrieved.status, "RetrievedHome", "placement status must be RetrievedHome");

      break;
    }

    view = await stepQuiet(ctx, view, QUIET_ALLOW_FOOD, ["grain_utilization"]);
  }
  assert.equal(playedE003, true, "E003 was played through the Web UI");

  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.round, roundPlayed);
    assert.equal(loaded.public.players[0].supply.food, foodBefore - 1);
    assert.equal(loaded.public.workers_placed[0], 1);
    assert.equal(loaded.public.used_by_player[0].includes("grain_utilization"), false);
    assert.equal(loaded.public.players[0].played_cards.includes("E003"), false);
    assert.equal(loaded.hand.includes("E003"), false);
  });
  const reloadedSave = await readSave(ctx);
  assert.equal(reloadedSave.game.cards.hands[1].includes("E003"), true,
    "left neighbor retains E003 after save/reload");

  // Re-place the returned worker in the same round through the Web UI.
  const replaySpace = REPLAY_SPACES.find(space => view.legal.includes(space));
  assert.ok(replaySpace, "a legal space must exist to re-place the returned worker");
  await ctx.reload();
  await ctx.openSpace(replaySpace);
  const [request, replayed] = await Promise.all([
    ctx.page.waitForRequest(r => new URL(r.url()).pathname === "/api/play" && r.method() === "POST"),
    ctx.uiPost("/api/play", () => ctx.page.locator("#confirm").click()),
  ]);
  assert.equal(replayed.ok, true, replayed.text);
  assert.equal(request.postDataJSON().space, replaySpace, "the selected extra placement was submitted");
  let afterReplay = replayed.view;
  if (afterReplay.harvest) afterReplay = await finishHarvest(api, afterReplay);
  // Verify the actual canonical placement record even when the round advances
  // and the per-round occupancy is cleared. A final round does not increment
  // the counter: finish_round_end_after_pause sets finished=true at round 14.
  const committedReplay = await readSave(ctx);
  const newEvents = committedReplay.game.log.events.slice(reloadedSave.game.log.events.length);
  const ownerPlacements = newEvents.filter(event =>
    event.kind === "work" && event.player === 0);
  assert.equal(ownerPlacements.length, 1, "one actual returned-worker placement was committed");
  assert.equal(ownerPlacements[0]?.payload?.Work?.action?.space, replaySpace,
    "the engine recorded the same submitted space as a Work event");
  const p = afterReplay.public;
  const diagnostic = JSON.stringify({roundPlayed, round: p.round, finished: p.finished,
    active: p.active_player, placed: p.workers_placed, quota: p.work_quota,
    decision: afterReplay.decision, harvest: afterReplay.harvest?.phase});
  assert.equal(afterReplay.decision, null, diagnostic);
  assert.equal(afterReplay.harvest, null, diagnostic);
  if (p.finished) {
    assert.equal(roundPlayed, 14, diagnostic);
    assert.equal(p.round, 14, diagnostic);
    assert.deepEqual(p.workers_placed, p.work_quota, diagnostic);
  } else if (p.round === roundPlayed) {
    assert.equal(p.workers_placed[0], 2,
      "the actual extra placement consumes P0's returned second worker: " + diagnostic);
    assert.equal(p.used_by_player[0].includes(replaySpace), true,
      "the extra placement is committed on the selected action space: " + diagnostic);
    assert.ok(p.workers_placed.some((placed, seat) => placed < p.work_quota[seat]),
      "an unfinished same-round state requires an actual unplaced worker: " + diagnostic);
    assert.ok(p.active_player !== 0 || p.workers_placed[0] < p.work_quota[0],
      "P0 must not be asked to place after its quota is exhausted: " + diagnostic);
  } else {
    assert.equal(p.round, roundPlayed + 1, diagnostic);
  }
  await saveReload(ctx, loaded => {
    assert.deepEqual(loaded.public, afterReplay.public);
  });
  assert.equal((await readSave(ctx)).game.log.integrity_hash,
    committedReplay.game.log.integrity_hash);
  assert.deepEqual(errors, []);
});

test("E003: rejects play without Grain Utilization worker and without 1 food", {
  timeout: 240000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_E003_NEG", {grain: 6}, [
    {OnPlayPlowField: {fields: 1, adjacent: false, vegetable_only: false}},
  ]);
  const ctx = await start(t, {
    players: 2,
    cardIds: ["E003", "E2E_SETUP_E003_NEG"],
    definitions: {E2E_SETUP_E003_NEG: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_E003_NEG");
  let checkedNoWorker = false;
  let checkedNoFood = false;

  for (let step = 0; step < 300 && !(checkedNoWorker && checkedNoFood); step++) {
    if (view.harvest) {
      view = await finishHarvest(api, view);
      continue;
    }
    assert.equal(view.decision, null, `unexpected decision ${view.decision?.type}`);
    assert.equal(view.public.finished, false, "game finished before negative E003 checks");

    const me = view.public.players[0];
    const playSpace = PLAY_SPACES.find(space => view.legal.includes(space));

    // Negative 1: no worker on Grain Utilization (even with food >= 1).
    if (!checkedNoWorker && playSpace && !view.public.used_by_player[0].includes("grain_utilization")) {
      assert.ok(me.supply.food >= 1);
      await assertRejectedAtomically(ctx, view, playSpace);
      checkedNoWorker = true;
      continue;
    }

    // Negative 2: worker IS on Grain Utilization, but food is 0 after R4 harvest.
    if (checkedNoWorker && !checkedNoFood && view.public.round >= 5 && me.supply.food === 0) {
      const fields = emptyFieldCells(me);
      if (view.public.workers_placed[0] === 0 &&
        view.legal.includes("grain_utilization") &&
        PLAY_SPACES.filter(space => view.legal.includes(space)).length === 2 &&
        fields.length > 0 &&
        me.supply.grain >= 1) {
        view = await sowOneGrainViaUi(ctx, fields[0]);
        if (view.harvest) {
          view = await finishHarvest(api, view);
          continue;
        }
        const space = PLAY_SPACES.find(id => view.legal.includes(id));
        assert.ok(space && view.public.used_by_player[0].includes("grain_utilization"));
        assert.equal(view.public.players[0].supply.food, 0);
        await assertRejectedAtomically(ctx, view, space);
        checkedNoFood = true;
        break;
      }
    }

    view = await stepQuiet(ctx, view, QUIET_NON_FOOD, ["grain_utilization"]);
  }

  assert.equal(checkedNoWorker, true, "verified no-worker rejection");
  assert.equal(checkedNoFood, true, "verified zero-food rejection");
  assert.deepEqual(errors, []);
});

test("E003: passes to clockwise left neighbor (seat 1) in 3-player game, not seat 2", {
  timeout: 240000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_E003_3P", {food: 2, grain: 6}, [
    {OnPlayPlowField: {fields: 4, adjacent: false, vegetable_only: false}},
  ]);
  const ctx = await start(t, {
    players: 3,
    cardIds: ["E003", "E2E_SETUP_E003_3P"],
    definitions: {E2E_SETUP_E003_3P: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_E003_3P");
  let verified = false;

  for (let step = 0; step < 300; step++) {
    if (view.harvest) {
      view = await finishHarvest(api, view);
      continue;
    }
    assert.equal(view.decision, null, `unexpected decision ${view.decision?.type}`);
    assert.equal(view.public.finished, false, "game finished before 3p E003 play");

    const me = view.public.players[0];
    const playSpace = PLAY_SPACES.find(space => view.legal.includes(space));
    if (view.public.used_by_player[0].includes("grain_utilization") &&
      playSpace && me.supply.food >= 1) {
      assert.equal(view.detail_hints[playSpace].minors.includes("E003"), true);
      view = await playMinor(ctx, "E003", playSpace);
      const save = await readSave(ctx);
      assert.equal(save.game.cards.hands[0].includes("E003"), false, "leaves seat 0");
      assert.equal(save.game.cards.hands[1].includes("E003"), true, "passes to seat 1 (left)");
      assert.equal(save.game.cards.hands[2].includes("E003"), false, "must not pass to seat 2");
      verified = true;
      break;
    }

    const fields = emptyFieldCells(me);
    if (view.public.workers_placed[0] === 0 &&
      view.legal.includes("grain_utilization") &&
      PLAY_SPACES.filter(space => view.legal.includes(space)).length === 2 &&
      fields.length > 0 && me.supply.grain >= 1 && me.supply.food >= 1) {
      view = await sowOneGrainViaUi(ctx, fields[0]);
      continue;
    }

    view = await stepQuiet(ctx, view, QUIET_ALLOW_FOOD, ["grain_utilization"]);
  }

  assert.equal(verified, true, "verified 3-player left-neighbor hand destination");
  await saveReload(ctx, () => {});
  const reloaded = await readSave(ctx);
  assert.equal(reloaded.game.cards.hands[1].includes("E003"), true);
  assert.equal(reloaded.game.cards.hands[2].includes("E003"), false);
  assert.deepEqual(errors, []);
});
