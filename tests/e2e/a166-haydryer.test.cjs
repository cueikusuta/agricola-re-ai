"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playOccupation, safe, setupOccupation, start,
} = require("./support/verify-batch7.cjs");

// Known gap: A166's optional before-harvest cattle purchase is not presented by
// the Web. A farm with an empty pasture and enough food reaches the harvest
// start with `decision: null` and the harvest proceeds without the offer.
// Enable once the optional Web decision is wired.
test("A166: Haydryer offers to buy 1 cattle for 4 food minus 1 per pasture before each harvest", {
  timeout: 240000,
  todo: "A166's before-harvest optional cattle purchase is not presented in the Web (decision null)",
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A166", {food: 20, wood: 16, reed: 4});
  const ctx = await start(t, {
    players: 4,
    cardIds: ["A166", "E2E_SETUP_A166"],
    definitions: {E2E_SETUP_A166: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A166");
  view = await driveUntil(api, view, v => v.legal.includes("fencing"), idle);
  view = await api("/api/play", {space: "fencing", detail: {Fence: {pastures: [[1, 2]]}}});
  assert.equal(view.public.players[0].pastures.length, 1, "an empty pasture can hold the cattle");

  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0, safe);
  view = await playOccupation(ctx, "A166", "lessons");
  assert.ok(view.public.players[0].played_cards.includes("A166"));

  for (let step = 0; step < 120 && !view.harvest && !view.decision; step++) {
    if (view.public.finished) break;
    const action = safe(view);
    assert.ok(action, `no safe action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: action[1]});
  }
  assert.ok(view.harvest, "the harvest round was reached");
  assert.ok([4, 7, 9, 11, 13, 14].includes(view.public.round),
    `reached harvest in round ${view.public.round}`);
  const player = view.public.players[0];
  const cost = Math.max(0, 4 - (player.pastures?.length ?? 0));
  assert.ok(player.supply.food >= cost,
    `the owner can pay the ${cost} food price (has ${player.supply.food})`);
  assert.ok(view.decision, "an optional cattle purchase decision is offered before the harvest");
  assert.deepEqual(errors, []);
});
