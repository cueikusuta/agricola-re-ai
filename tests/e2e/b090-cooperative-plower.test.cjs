"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, safe, saveReload, setupOccupation, start,
} = require("./support/verify-batch11.cjs");

// Known Web gap: when Grain Seeds is occupied, Farmland triggers the B090
// optional extra plow as decision type "plow_fields", but web/index.html has
// no renderer for it. The browser shows only the generic unsupported-choice
// notice with zero buttons, so the extra field cannot be chosen.
test("B090: Cooperative Plower offers the optional extra field in the browser", {
  timeout: 180000,
  todo: "plow_fields decision has no Web UI renderer (notice shows unsupported choice, 0 buttons)",
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B090", {food: 20});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["B090", "E2E_SETUP_B090"],
    definitions: {E2E_SETUP_B090: setup},
  });
  const {api, errors, page} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B090");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, safe);
  view = await playOccupation(ctx, "B090");
  assert.ok(view.public.players[0].played_cards.includes("B090"));

  view = await driveUntil(api, view,
    v => v.legal.includes("farmland") && v.legal.includes("grain_seeds") &&
      v.public.workers_placed[0] === 0 && v.public.active_player === 0 && !v.decision,
    safe);
  const fieldsBefore = view.public.players[0].farm
    .filter(c => c.tile && typeof c.tile === "object" && c.tile.Field).length;
  view = await api("/api/play", {space: "grain_seeds", detail: "None"});
  assert.ok(!view.legal.includes("grain_seeds"), "Grain Seeds is now occupied");

  view = await driveUntil(api, view,
    v => v.legal.includes("farmland") && v.public.workers_placed[0] === 1 &&
      v.public.active_player === 0 && !v.decision, safe);
  const cell = view.public.players[0].farm.findIndex(item => item.tile === "Empty");
  view = await api("/api/play", {space: "farmland", detail: {Plow: {cell}}});
  assert.equal(view.decision?.type, "plow_fields", "the extra B090 plow is offered");
  assert.equal(view.decision.source_card, "B090");
  const fieldsAfterBase = view.public.players[0].farm
    .filter(c => c.tile && typeof c.tile === "object" && c.tile.Field).length;
  assert.equal(fieldsAfterBase, fieldsBefore + 1, "the base Farmland plow happened");

  await page.reload();
  await page.waitForFunction(() => state?.decision?.type === "plow_fields" && !busy);
  const site = view.decision.valid_sites[0];
  const choice = page.locator("#actions").getByRole("button", {name: `マス${site}に畑`, exact: true});
  assert.equal(await choice.isVisible(), true,
    "the Web must offer a button to plow the extra field");
  const resolved = await ctx.uiPost("/api/decision", () => choice.click());
  const fieldsAfterExtra = resolved.public.players[0].farm
    .filter(c => c.tile && typeof c.tile === "object" && c.tile.Field).length;
  assert.equal(fieldsAfterExtra, fieldsAfterBase + 1, "the extra field is plowed on acceptance");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B090"));
  });
  assert.deepEqual(errors, []);
});
