"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, safe, saveReload, setupOccupation, start,
} = require("./support/verify-batch11.cjs");

// Known Web gap: after Day Laborer, the engine raises B091's optional extra
// plow (PendingKind::PlowFields, source_card B091), but the Web play handler
// only keeps A091/B090 interactive. For B091 the optional plow is resolved
// with the headless default: the field is plowed automatically and no
// decision or decline choice is ever shown in the browser.
test("B091: Day Laborer offers the optional extra field choice in the browser", {
  timeout: 180000,
  todo: "the optional B091 plow is auto-applied (decision is null, field count 0 -> 1)",
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B091", {food: 20});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["B091", "E2E_SETUP_B091"],
    definitions: {E2E_SETUP_B091: setup},
  });
  const {api, errors, page} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B091");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, safe);
  view = await playOccupation(ctx, "B091");
  assert.ok(view.public.players[0].played_cards.includes("B091"));

  view = await driveUntil(api, view,
    v => v.legal.includes("day_laborer") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision, safe);
  const fieldsBefore = view.public.players[0].farm
    .filter(c => c.tile && typeof c.tile === "object" && c.tile.Field).length;
  view = await api("/api/play", {space: "day_laborer", detail: "None"});
  assert.equal(view.decision?.type, "farmland_plow",
    "the optional extra plow must be offered as a choice instead of auto-applied");
  if (view.decision?.type === "farmland_plow") {
    assert.equal(view.decision.source_card, "B091");
    await page.reload();
    await page.waitForFunction(() => state?.decision?.type === "farmland_plow" && !busy);
    const site = view.decision.valid_sites[0];
    const accept = page.locator("#actions").getByRole("button", {name: `マス${site}に畑`, exact: true});
    assert.equal(await accept.isVisible(), true, "a field site button is offered");
    const resolved = await ctx.uiPost("/api/decision", () => accept.click());
    const fieldsAfter = resolved.public.players[0].farm
      .filter(c => c.tile && typeof c.tile === "object" && c.tile.Field).length;
    assert.equal(fieldsAfter, fieldsBefore + 1, "the extra field is plowed");
  }
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B091"));
  });
  assert.deepEqual(errors, []);
});
