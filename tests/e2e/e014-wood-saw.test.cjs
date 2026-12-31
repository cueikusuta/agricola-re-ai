"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playMinor, playOccupation, richOccupation, start,
} = require("./support/verify-batch24.cjs");

const owner = view => view.public.players[0];

// E014 伐採のこぎり (Wood Saw): cost 1 wood. While every other player has more
// family members than you, you may take a Build Rooms action without placing a
// person.
test("E014: the free-action menu offers the anytime Build Rooms when all others have more family", {
  timeout: 300000,
  todo: "他全員の家族が自分より多い条件が成立しても、Web の anytime 操作に E014 の部屋建設が現れない",
}, async t => {
  const ctx = await start(t, {
    players: 4,
    cardIds: ["E014", "E2E_SETUP_E014"],
    definitions: {E2E_SETUP_E014: richOccupation("E2E_SETUP_E014")},
  });
  const {api, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && v.hand.includes("E2E_SETUP_E014"),
    idle, 400);
  view = await playOccupation(ctx, "E2E_SETUP_E014");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      !v.decision && !v.harvest && v.hand.includes("E014"),
    idle, 700);
  view = await playMinor(ctx, "E014");
  assert.ok(owner(view).played_cards.includes("E014"));

  let offered = false;
  for (let step = 0; step < 400 && !offered; step++) {
    if (view.harvest) {
      view = await api("/api/harvest", {feeding: {
        priorities: ["stored_food", "joinery", "pottery", "basketry", "vegetables", "grain", "sheep", "boar", "cattle"],
        preserve_pairs_first: false,
        extra_crafting: [],
      }});
      while (view.harvest) view = await api("/api/harvest", {breeding: {births: []}});
      continue;
    }
    if (view.public.finished) break;
    assert.equal(view.decision, null, `unexpected decision ${JSON.stringify(view.decision)}`);
    const families = view.public.players.map(player => player.family);
    const condition = families.slice(1).every(count => count > families[0]);
    if (condition && view.public.active_player === 0 &&
      view.public.workers_placed[0] < view.public.work_quota[0]) {
      offered = (view.free_action_hints?.exchanges ?? [])
        .some(item => item.CardAnytime?.card_id === "E014");
      if (offered) break;
    }
    const action = idle(view);
    assert.ok(action, `no filler action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: "None"});
  }
  assert.ok(offered, "E014's anytime Build Rooms action is offered once the family condition holds");
  assert.deepEqual(errors, []);
});
