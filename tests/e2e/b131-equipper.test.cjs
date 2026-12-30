"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, setupOccupation, start,
} = require("./support/verify-batch12.cjs");

function quietPick(v) {
  const space = ["fishing", "day_laborer", "grain_seeds", "reed_bank", "meeting_place"]
    .find(id => v.legal.includes(id));
  return space ? [space, "None"] : null;
}

test("B131: Equipper offers to play a minor improvement after using a wood accumulation space", {
  timeout: 180000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B131", {food: 20});
  const minor = {id: "E2E_MINOR_B131", kind: "minor_improvement", cost: [], points: 0, effects: []};
  const choiceMinor = {
    id: "E2E_MINOR_B131_CHOICE", kind: "minor_improvement", cost: [], points: 0,
    effects: [{OnPlayChoiceGain: {options: [
      {good: "clay", amount: 1, per_animal: null},
      {good: "wood", amount: 1, per_animal: null},
    ]}}],
  };
  const ctx = await start(t, {
    players: 3,
    cardIds: ["B131", "E2E_SETUP_B131", "E2E_MINOR_B131", "E2E_MINOR_B131_CHOICE"],
    definitions: {
      E2E_SETUP_B131: setup,
      E2E_MINOR_B131: minor,
      E2E_MINOR_B131_CHOICE: choiceMinor,
    },
  });
  const {api, errors, page} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B131");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quietPick);
  view = await playOccupation(ctx, "B131");
  assert.ok(view.public.players[0].played_cards.includes("B131"));
  view = await driveUntil(api, view,
    v => v.legal.includes("forest") && v.public.active_player === 0 &&
      v.public.workers_placed[0] < 2 && !v.decision && !v.harvest, quietPick, 400);
  view = await api("/api/play", {space: "forest", detail: "None"});
  const savedAfter = await api("/api/save", {});
  const gameAfter = JSON.parse(savedAfter.save_text).game;
  assert.ok(view.decision, "B131 must offer playing 1 minor improvement after Forest " + JSON.stringify({round:view.public.round,active:view.public.active_player,workers:view.public.workers_placed,legal:view.legal,played:view.public.players[0].played_cards,decision:view.decision,hand:gameAfter.cards.hands[0],pending:gameAfter.pending,defs:gameAfter.card_set.definitions.filter(d=>["B131","E2E_MINOR_B131","E2E_MINOR_B131_CHOICE"].includes(d.id)).map(d=>({id:d.id,effects:d.effects}))}));
  assert.equal(view.decision.options.filter(option => option.card_id === "E2E_MINOR_B131_CHOICE").length, 2,
    "a choice minor exposes one option per printed choice");
  await page.reload();
  await page.waitForFunction(() => state?.decision && !busy);
  assert.ok(await page.locator("#actions button").count() > 0,
    "the minor improvement choice must be operable in the browser");
  const choiceIndex = view.decision.options.findIndex(option =>
    option.card_id === "E2E_MINOR_B131_CHOICE" && option.option === 0);
  assert.ok(choiceIndex >= 0, "the choice minor's first option is offered");
  const clayBefore = view.public.players[0].supply.clay;
  const played = await ctx.uiPost("/api/decision",
    () => page.locator("#b131Minor_" + choiceIndex).click());
  assert.equal(played.ok, true, played.text);
  assert.ok(played.view.public.players[0].played_cards.includes("E2E_MINOR_B131_CHOICE"));
  assert.equal(played.view.public.players[0].supply.clay, clayBefore + 1,
    "choosing the clay option grants 1 clay");
  assert.deepEqual(errors, []);
});
