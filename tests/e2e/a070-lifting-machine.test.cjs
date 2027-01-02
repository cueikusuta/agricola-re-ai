"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {drive, idleAction, playMinor, playOccupation, start} = require("./support/verify-batch2.cjs");

// A070 掘り取り機 (Lifting Machine): "収穫のないラウンドが終わるたびに、畑1つ
// だけから野菜1をあなたのストックに移せる。" The end-of-round lift is optional
// and the owner chooses the source field; the move is never a field phase.
async function openLiftingOffer(t) {
  const setup = {
    id: "E2E_SETUP_A070", kind: "occupation", cost: [], points: 0,
    effects: [
      {OnPlayGain: {good: "wood", amount: 4}},
      {OnPlayGain: {good: "food", amount: 24}},
      {OnPlayGain: {good: "vegetable", amount: 2}},
      {OnPlayPlowField: {fields: 3, adjacent: false, vegetable_only: false}},
      {OnPlaySowCrop: {crop: "vegetable", max_fields: 1}},
    ],
  };
  const ctx = await start(t, {cardIds: ["A070", "E2E_SETUP_A070"], definitions: {E2E_SETUP_A070: setup}});
  const {api} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A070");
  view = await drive(api, view, v => v.legal.includes("meeting_place") && !v.decision, v => idleAction(v));
  const before = view.public.players[0];
  const fieldBefore = before.farm.filter(c => c.tile?.Field?.crop === "vegetable")
    .map(c => c.tile.Field.remaining);
  const vegetableBefore = before.supply.vegetable;
  view = await playMinor(ctx, "A070");
  assert.ok(view.public.players[0].played_cards.includes("A070"));
  assert.equal(view.decision?.type, "returning_home_decision",
    "A070 must present the optional lift decision before moving a vegetable out of a field");
  assert.equal(view.decision?.source_card, "A070");
  assert.equal(view.decision?.player, 0);
  const after = view.public.players[0];
  assert.deepEqual(
    after.farm.filter(c => c.tile?.Field?.crop === "vegetable").map(c => c.tile.Field.remaining),
    fieldBefore,
    "no vegetable moves before the owner accepts the optional lift",
  );
  assert.equal(after.supply.vegetable, vegetableBefore, "the supply does not gain a vegetable without a choice");
  return {ctx, view, fieldBefore, vegetableBefore};
}

test("A070: Lifting Machine offers the optional end-of-round field vegetable lift", {
  timeout: 240000,
}, async t => {
  const {ctx, view, fieldBefore, vegetableBefore} = await openLiftingOffer(t);
  const {page, errors} = ctx;
  const options = view.decision.options ?? [];
  assert.ok(options.length >= 1, "the planted vegetable field is an option");
  const cell = view.public.players[0].farm.findIndex(c => c.tile?.Field?.crop === "vegetable");
  const optionIndex = options.findIndex(option => option.label.includes("畑" + (cell + 1)));
  assert.ok(optionIndex >= 0, `the planted vegetable field is listed: ${JSON.stringify(options)}`);
  const accepted = await ctx.uiPost("/api/decision", () =>
    page.getByRole("button", {name: options[optionIndex].label, exact: true}).click());
  assert.equal(accepted.ok, true, accepted.text);
  const after = accepted.view.public.players[0];
  assert.equal(after.supply.vegetable, vegetableBefore + 1, "the chosen field vegetable moves to the supply");
  assert.equal(after.farm[cell].tile.Field?.remaining ?? 0, fieldBefore[0] - 1,
    "the chosen vegetable field loses exactly one vegetable");
  assert.deepEqual(errors, []);
});

test("A070: declining the optional lift leaves the field vegetable untouched", {
  timeout: 240000,
}, async t => {
  const {ctx, view, fieldBefore, vegetableBefore} = await openLiftingOffer(t);
  const {page, errors} = ctx;
  const declined = await ctx.uiPost("/api/decision", () =>
    page.getByRole("button", {name: "辞退する", exact: true}).click());
  assert.equal(declined.ok, true, declined.text);
  const after = declined.view.public.players[0];
  assert.equal(after.supply.vegetable, vegetableBefore, "declining gives no vegetable");
  assert.deepEqual(
    after.farm.filter(c => c.tile?.Field?.crop === "vegetable").map(c => c.tile.Field.remaining),
    fieldBefore,
    "declining leaves the vegetable fields untouched",
  );
  assert.deepEqual(errors, []);
});
