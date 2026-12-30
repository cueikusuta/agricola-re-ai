"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, safe, setupOccupation, start,
} = require("./support/verify-batch11.cjs");

// Known Web gap: B096 schedules wood on the next two odd round spaces and
// promises a Minor Improvement action at those round starts. The round-start
// delivery is exposed as decision type "unsupported", so the browser shows
// only the generic unsupported-choice notice with zero buttons; neither the
// scheduled wood nor the Minor Improvement action can be taken.
test("B096: Tree Farm Joiner offers its round-start wood and Minor Improvement action in the browser", {
  timeout: 180000,
  todo: "the round-3 delivery arrives as decision type unsupported (0 buttons, scheduled wood not collected)",
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B096", {food: 20});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["B096", "E2E_SETUP_B096"],
    definitions: {E2E_SETUP_B096: setup},
  });
  const {api, errors, page} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B096");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, safe);
  await ctx.reload();
  await ctx.openSpace("lessons");
  await page.locator("#occupation").selectOption("B096");
  const played = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  view = played.view;
  assert.ok(view.public.players[0].played_cards.includes("B096"));

  const pick = v => {
    const space = ["clay_pit", "reed_bank", "hollow", "grain_seeds"].find(id => v.legal.includes(id));
    return space ? [space, "None"] : null;
  };
  for (let step = 0; step < 30; step++) {
    if (view.public.round === 3) break;
    assert.equal(view.decision, null);
    assert.ok(!view.harvest, "no harvest before round 3");
    const action = pick(view);
    assert.ok(action, `no quiet action at round ${view.public.round}`);
    const woodBefore = view.public.players[0].supply.wood;
    view = await api("/api/play", {space: action[0], detail: action[1]});
    if (view.public.round === 3) {
      assert.equal(view.public.players[0].supply.wood, woodBefore + 1,
        "the scheduled wood on round 3 is collected at the start of the round");
    }
  }
  assert.equal(view.public.round, 3, "round 3 started");
  await page.reload();
  await page.waitForFunction(() => state !== null && !busy);
  const offer = page.locator("#actions button")
    .filter({hasText: /小さい進歩|小進歩|進歩/});
  assert.ok(await offer.count() > 0,
    "the browser must offer the scheduled round-start Minor Improvement action");
  assert.deepEqual(errors, []);
});
