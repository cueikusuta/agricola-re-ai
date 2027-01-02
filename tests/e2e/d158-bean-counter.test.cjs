"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, idle, playOccupation, richSetup, saveReload, start,
} = require("./support/verify-batch22.cjs");

const owner = view => view.public.players[0];
const counter = view => view.public.card_accumulations?.["0"]?.D158?.food ?? 0;

// D158 マメな会計士 (Bean Counter): each time the owner uses an action space
// in rounds 1-8, 1 food goes onto the card; once 3 food are on it, they move
// to the owner's supply.
test("D158: action-space uses put food on the card and the third one pays it out", {
  timeout: 400000,
}, async t => {
  const ctx = await start(t, {
    players: 4,
    cardIds: ["D158", "E2E_SETUP_D158"],
    definitions: {E2E_SETUP_D158: richSetup("E2E_SETUP_D158")},
  });
  const {api, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && v.hand.includes("E2E_SETUP_D158"),
    idle, 400);
  view = await playOccupation(ctx, "E2E_SETUP_D158");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.hand.includes("D158") && !v.decision && !v.harvest,
    idle, 600);
  view = await playOccupation(ctx, "D158");
  assert.ok(owner(view).played_cards.includes("D158"));
  assert.equal(counter(view), 1, "playing the occupation itself used an action space");

  const woodSpaces = ["forest", "copse", "grove"];
  for (let step = 0; step < 600; step++) {
    if (view.harvest) { view = await finishHarvest(api, view); continue; }
    assert.equal(view.decision, null);
    if (view.public.active_player === 0 && !view.public.finished) {
      const space = woodSpaces.find(id => view.legal.includes(id));
      if (space && counter(view) >= 2) {
        const beforeFood = owner(view).supply.food;
        view = await api("/api/play", {space, detail: "None"});
        assert.equal(owner(view).supply.food, beforeFood + 3,
          "the third food on the card pays all 3 to the owner's supply");
        assert.equal(counter(view), 0, "the card counter resets after paying out");
        await saveReload(ctx, loaded => {
          assert.ok(loaded.public.players[0].played_cards.includes("D158"));
        });
        assert.deepEqual(errors, []);
        return;
      }
    }
    const action = idle(view);
    assert.ok(action, "a legal filler action exists");
    view = await api("/api/play", {space: action[0], detail: "None"});
  }
  assert.fail("the three-counter payout was never reached");
});
