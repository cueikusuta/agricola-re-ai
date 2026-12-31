"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playMinor, playOccupation, richSetup, saveReload, start,
} = require("./support/verify-batch22.cjs");

const owner = view => view.public.players[0];
const plainOccupation = id => ({id, kind: "occupation", cost: [], points: 0, effects: []});

// E024 野心 (Ambition): when the minor-improvement action is taken, the
// owner may build a major improvement instead.
test("E024: the minor-improvement action offers a major improvement after E024 is played", {
  timeout: 400000,
}, async t => {
  const ctx = await start(t, {
    players: 4,
    cardIds: ["E024", "E2E_SETUP_E024", "E2E_O1", "E2E_O2"],
    definitions: {
      E2E_SETUP_E024: richSetup("E2E_SETUP_E024"),
      E2E_O1: plainOccupation("E2E_O1"),
      E2E_O2: plainOccupation("E2E_O2"),
    },
  });
  const {api, errors, page} = ctx;
  const ready = v => v.legal.includes("lessons") && v.public.active_player === 0 &&
    v.public.workers_placed[0] === 0 && !v.decision && !v.harvest;
  let view = await driveUntil(api, ctx.view, v => ready(v) && v.hand.includes("E2E_SETUP_E024"), idle, 400);
  view = await playOccupation(ctx, "E2E_SETUP_E024");
  view = await driveUntil(api, view, v => ready(v) && v.hand.includes("E2E_O1"), idle, 600);
  view = await playOccupation(ctx, "E2E_O1");
  view = await driveUntil(api, view, v => ready(v) && v.hand.includes("E2E_O2"), idle, 600);
  view = await playOccupation(ctx, "E2E_O2");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      v.hand.includes("E024") && !v.decision && !v.harvest,
    idle, 600);
  view = await playMinor(ctx, "E024");
  assert.ok(owner(view).played_cards.includes("E024"));

  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      !v.decision && !v.harvest,
    idle, 600);
  await ctx.reload();
  await ctx.openSpace("meeting_place");
  const options = await page.locator("#buyKind option").allTextContents();
  assert.ok(options.some(text => text.includes("主要改善")),
    "the Web offers the major-improvement variant of the minor action");
  const kinds = await page.locator("#buyKind option").evaluateAll(list => list.map(o => o.value));
  assert.ok(kinds.includes("major"), "the major choice is selectable");
  await page.locator("#buyKind").selectOption("major");
  const majorOptions = await page.locator("#d131Major option").evaluateAll(list => list.map(o => o.value));
  assert.ok(majorOptions.some(Boolean), "major improvement candidates are offered");
  const chosen = majorOptions.find(Boolean);
  await page.locator("#d131Major").selectOption(chosen);
  const played = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  assert.ok(owner(played.view).played_cards.includes("E024"));
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("E024"));
  });
  assert.deepEqual(errors, []);
});
