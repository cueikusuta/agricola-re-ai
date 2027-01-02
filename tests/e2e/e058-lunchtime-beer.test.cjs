"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, idle, reachFeeding, playMinor, playOccupation, richOccupation, saveReload, start,
} = require("./support/verify-batch24.cjs");

// E058 昼どきのビール (Lunchtime Beer): free minor improvement. At each harvest
// start, may skip the field and breeding phases to gain exactly 1 food instead.
test("E058: the harvest form offers skipping field and breeding for 1 food", {
  timeout: 300000,
}, async t => {
  const ctx = await start(t, {
    players: 2,
    cardIds: ["E058", "E2E_SETUP_E058"],
    definitions: {E2E_SETUP_E058: richOccupation("E2E_SETUP_E058")},
  });
  const {api, page, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && v.hand.includes("E2E_SETUP_E058"),
    idle, 400);
  view = await playOccupation(ctx, "E2E_SETUP_E058");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      !v.decision && !v.harvest && v.hand.includes("E058"),
    idle, 700);
  view = await playMinor(ctx, "E058");
  assert.ok(view.public.players[0].played_cards.includes("E058"));

  for (let step = 0; step < 80 && !view.harvest; step++) {
    const action = idle(view);
    assert.ok(action, `a filler action exists at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: "None"});
  }
  assert.ok(view.harvest, "the harvest was reached");
  await ctx.reload();
  await page.waitForFunction(() => state?.harvest && !busy);
  await page.getByRole("button", {name: "収穫の詳細を指定", exact: true}).click();
  const text = await page.locator("#editor").innerText();
  assert.ok(text.includes("昼どきのビール") || await page.locator("#e058Skip").count() > 0,
    "the harvest detail form offers the Lunchtime Beer skip option");
  await finishHarvest(api, view);
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("E058"));
  });
  assert.deepEqual(errors, []);
});

test("E058: an unplayed card cannot skip the owner's harvest", {timeout: 300000}, async t => {
  const {FEED} = require("./support/verify-batch7.cjs");
  const ctx = await start(t, {
    players: 2,
    cardIds: ["E058", "E2E_SETUP_E058"],
    definitions: {E2E_SETUP_E058: richOccupation("E2E_SETUP_E058")},
  });
  const view = await reachFeeding(ctx.api, ctx.view, idle);
  assert.ok(!view.public.players[0].played_cards.includes("E058"));
  assert.ok(!view.harvest.e058_skip_available);
  await assert.rejects(ctx.api("/api/harvest", {
    feeding: {...FEED, e058_skip_field_and_breeding: true},
  }), /E058 skip requires a played E058/);
  const next = await ctx.api("/api/harvest", {feeding: FEED});
  assert.equal(next.harvest.phase, "breeding");
});
