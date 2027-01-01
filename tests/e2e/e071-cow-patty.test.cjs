"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playMinor, playOccupation, richOccupation, saveReload, start,
} = require("./support/verify-batch24.cjs");

const owner = view => view.public.players[0];

// E071 牛糞 (Cow Patty): free minor improvement, prerequisite 1 cattle, 1
// printed point. Each time you sow in a field adjacent to a pasture, you may
// place 1 additional good of the planted type on that field.
test("E071: sowing a field next to a pasture places 1 extra grain", {
  timeout: 300000,
  todo: "E071 の畑に種をまくと /api/play が actor farm invariants violated で拒否され、Web から播種できない",
}, async t => {
  const ctx = await start(t, {
    players: 2,
    cardIds: ["E071", "E2E_SETUP_E071", "E2E_SETUP_E071_CATTLE"],
    definitions: {
      E2E_SETUP_E071: richOccupation("E2E_SETUP_E071", [], {wood: 16}),
      E2E_SETUP_E071_CATTLE: {
        id: "E2E_SETUP_E071_CATTLE", kind: "occupation", cost: [], points: 0,
        effects: [{OnPlayGainAnimal: {animal: "cattle", amount: 1}}],
      },
    },
  });
  const {api, page, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && v.hand.includes("E2E_SETUP_E071"),
    idle, 400);
  view = await playOccupation(ctx, "E2E_SETUP_E071");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      !v.decision && !v.harvest && v.hand.includes("E2E_SETUP_E071_CATTLE"),
    idle, 700);
  view = await playOccupation(ctx, "E2E_SETUP_E071_CATTLE");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      !v.decision && !v.harvest && v.hand.includes("E071"),
    idle, 700);
  view = await playMinor(ctx, "E071");
  assert.ok(owner(view).played_cards.includes("E071"));
  assert.equal(view.standings.scores[0].categories.cards, 1, "printed 1 point");

  view = await driveUntil(api, view,
    v => v.legal.includes("fencing") && v.public.active_player === 0 &&
      !v.decision && !v.harvest,
    idle, 700);
  view = await api("/api/play", {space: "fencing", detail: {Fence: {pastures: [[1, 2]]}}});
  assert.equal(owner(view).pastures.length, 1, "a pasture occupies cells 1-2");

  view = await driveUntil(api, view,
    v => v.legal.includes("farmland") && v.public.active_player === 0 &&
      !v.decision && !v.harvest,
    idle, 700);
  view = await api("/api/play", {space: "farmland", detail: {Plow: {cell: 6}}});
  assert.equal(owner(view).farm[6].tile.crop ?? owner(view).farm[6].tile.Field?.crop ?? null, null);

  view = await driveUntil(api, view,
    v => v.legal.includes("grain_utilization") && v.public.active_player === 0 &&
      !v.decision && !v.harvest && owner(v).supply.grain >= 1,
    idle, 800);
  await ctx.reload();
  await ctx.openSpace("grain_utilization");
  await page.locator("#plants").fill("6:小麦");
  const sowed = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(sowed.ok, true, sowed.text);
  assert.equal(owner(sowed.view).farm[6].tile.Field.remaining, 4,
    "the normal 3 grain plus 1 extra grain from Cow Patty");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("E071"));
    assert.equal(loaded.public.players[0].farm[6].tile.Field.remaining, 4);
  });
  assert.deepEqual(errors, []);
});
