"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  finishHarvest,
  playMinor,
  playOccupation,
  readSave,
  saveReload,
  setupOccupation,
  start,
} = require("./support/verify-batch7.cjs");

const owner = v => v.public.players[0];
const quietSpaces = [
  "day_laborer", "fishing", "forest", "clay_pit",
  "reed_bank", "hollow", "copse", "grove", "grain_seeds",
];
const quiet = v => {
  const space = quietSpaces.find(id => v.legal.includes(id));
  return space ? [space, "None"] : null;
};

async function driveUntilOrDecision(api, view, done, maxSteps = 200) {
  let current = view;
  for (let i = 0; i < maxSteps; i++) {
    if (current.decision) return current;
    if (current.harvest) {
      current = await finishHarvest(api, current);
      continue;
    }
    if (current.public.finished || done(current)) return current;
    const action = quiet(current);
    assert.ok(action, `no legal filler space at round ${current.public.round}`);
    current = await api("/api/play", {space: action[0], detail: action[1]});
  }
  throw new Error("driveUntilOrDecision exceeded step budget");
}

async function assertReplayMatches(ctx, view) {
  const before = await readSave(ctx);
  assert.ok(before.game.log.integrity_hash, "canonical save must carry integrity_hash");
  const loaded = await saveReload(ctx, restored => {
    assert.deepEqual(restored.public, view.public);
    assert.deepEqual(restored.decision, view.decision);
  });
  const after = await readSave(ctx);
  assert.equal(after.game.log.integrity_hash, before.game.log.integrity_hash);
  return loaded;
}

async function setupAndPlayE028(t, minRound = 1, food = 20) {
  const setup = "E2E_SETUP_E028";
  const ctx = await start(t, {
    players: 2,
    cardIds: ["E028", "A101", setup],
    definitions: {
      [setup]: setupOccupation(setup, {wood: 1, food}),
    },
  });
  let view = await driveUntilOrDecision(ctx.api, ctx.view, v => v.legal.includes("lessons"));
  assert.equal(view.decision, null);
  view = await playOccupation(ctx, setup, "lessons");
  view = await driveUntilOrDecision(
    ctx.api,
    view,
    v => v.public.round >= minRound && v.legal.includes("meeting_place"),
  );
  assert.equal(view.decision, null);
  const woodBeforePlay = owner(view).supply.wood;
  assert.ok(woodBeforePlay >= 1, `expected >= 1 wood to play E028, got ${woodBeforePlay}`);
  const playRound = view.public.round;
  view = await playMinor(ctx, "E028", "meeting_place");
  assert.ok(owner(view).played_cards.includes("E028"));
  assert.equal(owner(view).supply.wood, woodBeforePlay - 1, "E028 costs 1 wood");
  return {ctx, view, playRound};
}

test("E028: schedules round+3 marker, survives pending reload, and plays A101 without Lessons fee", {
  timeout: 120000,
}, async t => {
  const {ctx, view: played, playRound} = await setupAndPlayE028(t, 1, 20);
  let view = played;
  const targetRound = playRound + 3;
  assert.ok(targetRound <= 14);
  assert.deepEqual(owner(view).round_space_deliveries, {
    [String(targetRound)]: [{
      card_id: "E028",
      payload: "marker",
      action: {choose_action: {options: ["free_occupation"]}},
    }],
  });
  assert.equal(view.public.players[1].round_space_deliveries, undefined);

  view = await driveUntilOrDecision(ctx.api, view, () => false);
  assert.ok(view.decision, "expected E028 decision at start of reserved round");
  assert.equal(view.public.round, targetRound, "E028 must fire only at play_round + 3");
  assert.equal(view.decision.type, "e028_play");
  const optionIndex = view.decision.options.indexOf("A101");
  assert.ok(optionIndex >= 0, `A101 must be offered in ${JSON.stringify(view.decision.options)}`);

  // Pending save/reload must keep the E028 decision and canonical hash intact.
  view = await assertReplayMatches(ctx, view);
  await ctx.reload();
  const playButton = ctx.page.locator(`#e028Play_${optionIndex}`);
  await playButton.waitFor({state: "visible"});
  assert.equal(await ctx.page.locator("#e028Decline").isVisible(), true);

  const foodBefore = owner(view).supply.food;
  const woodBefore = owner(view).supply.wood;
  const accepted = await ctx.uiPost("/api/decision", () => playButton.click());
  assert.equal(accepted.ok, true, accepted.text);
  view = accepted.view;
  assert.equal(view.decision, null);
  assert.ok(owner(view).played_cards.includes("A101"));
  assert.equal(view.hand.includes("A101"), false);
  assert.equal(owner(view).supply.food, foodBefore, "E028 must waive the Lessons food surcharge");
  assert.equal(owner(view).supply.wood, woodBefore);
  assert.equal(owner(view).round_space_deliveries?.[String(targetRound)], undefined);
  await assertReplayMatches(ctx, view);
  assert.deepEqual(ctx.errors, []);
});

test("E028: declining consumes marker; playing at round 12+ schedules nothing past round 14", {
  timeout: 120000,
}, async t => {
  const first = await setupAndPlayE028(t, 1, 20);
  let view = await driveUntilOrDecision(first.ctx.api, first.view, () => false);
  assert.equal(view.public.round, first.playRound + 3);
  assert.equal(view.decision?.type, "e028_play");
  const foodBefore = owner(view).supply.food;
  await first.ctx.reload();
  const declined = await first.ctx.uiPost("/api/decision", () => first.ctx.page.locator("#e028Decline").click());
  assert.equal(declined.ok, true, declined.text);
  view = declined.view;
  assert.equal(view.decision, null);
  assert.ok(view.hand.includes("A101"), "declining must leave A101 in hand");
  assert.equal(owner(view).supply.food, foodBefore);
  assert.equal(owner(view).round_space_deliveries?.[String(first.playRound + 3)], undefined);
  await assertReplayMatches(first.ctx, view);
  assert.deepEqual(first.ctx.errors, []);

  // Round 12+ boundary: current_round + 3 > 14 places no marker and causes no error/decision.
  const late = await setupAndPlayE028(t, 12, 30);
  assert.ok(late.playRound >= 12);
  assert.deepEqual(Object.keys(owner(late.view).round_space_deliveries ?? {}), []);
  const end = await driveUntilOrDecision(late.ctx.api, late.view, v => v.public.finished);
  assert.equal(end.decision, null);
  assert.equal(end.public.finished, true);
  assert.deepEqual(late.ctx.errors, []);
});
