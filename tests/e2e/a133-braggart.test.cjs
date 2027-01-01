"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, playOccupation, playOccupationWhenReady, safe, saveReload, setupOccupation, start,
} = require("./support/verify-batch7.cjs");

const FREE_MINORS = ["B072", "C071", "D023", "D025", "E058"];

test("A133: Braggart scores threshold bonus points for improvements in front at the end of the game", {
  timeout: 300000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A133", {food: 30});
  const ctx = await start(t, {
    players: 3,
    cardIds: ["A133", ...FREE_MINORS, "E2E_SETUP_A133"],
    definitions: {E2E_SETUP_A133: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A133");
  view = await playOccupation(ctx, "A133", "extra_lessons");
  assert.ok(view.public.players[0].played_cards.includes("A133"));
  assert.equal(view.standings.scores[0].categories.card_bonus, 0, "0 minor improvements score no Braggart bonus");

  const remaining = [...FREE_MINORS];
  let bonusAtFive = null;
  for (let step = 0; step < 600 && !view.public.finished; step++) {
    if (view.decision) throw new Error(`unexpected decision ${view.decision.type}`);
    if (view.harvest) {
      view = await finishHarvest(api, view);
      continue;
    }
    const minor = remaining.find(id => view.hand.includes(id));
    if (minor && view.legal.includes("meeting_place")) {
      view = await api("/api/play", {space: "meeting_place", detail: {PlayMinor: {card_id: minor}}});
      remaining.splice(remaining.indexOf(minor), 1);
      if (remaining.length === 0) bonusAtFive = view.standings.scores[0].categories.card_bonus;
      continue;
    }
    const action = safe(view);
    assert.ok(action, `no legal setup action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: action[1]});
  }
  assert.equal(remaining.length, 0, "all five minor improvements were played");
  assert.equal(bonusAtFive, 2, "5 improvements in front grant 2 Braggart points");
  assert.equal(view.public.finished, true, "the game finishes");
  assert.equal(view.standings.scores[0].categories.card_bonus, 2);
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("A133"));
    assert.equal(loaded.standings.scores[0].categories.card_bonus, 2);
  });
  assert.deepEqual(errors, []);
});
