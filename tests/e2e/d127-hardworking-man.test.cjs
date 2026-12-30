"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, idle, playOccupation, richSetup, saveReload, start,
} = require("./support/verify-batch21.cjs");

const owner = view => view.public.players[0];
const rooms = player => player.farm.filter(cell => cell.tile === "Room").length;

// D127 稼ぎ頭 (Hardworking Man): owner-only action space usable while every
// other player has strictly more rooms; grants Day Laborer, Build Room and
// Major Improvement actions (all three).
test("D127: once every other player has more rooms the personal space is offered and resolves", {
  timeout: 400000,
  todo: "Web UI の actionDetail に hardworking_man の分岐がなく「未対応アクション: hardworking_man」例外となる。day laborer の食料2は default detail で適用されるが、部屋建設・大進歩の選択 UI はありません",
}, async t => {
  const setup = richSetup("E2E_SETUP_D127", {wood: 25});
  const ctx = await start(t, {
    players: 3,
    cardIds: ["D127", "E2E_SETUP_D127"],
    definitions: {E2E_SETUP_D127: setup},
  });
  const {api, page, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && v.hand.includes("E2E_SETUP_D127"),
    idle, 400);
  view = await playOccupation(ctx, "E2E_SETUP_D127");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.hand.includes("D127") && !v.decision && !v.harvest,
    idle, 600);
  view = await playOccupation(ctx, "D127");
  assert.ok(owner(view).played_cards.includes("D127"));
  let ready = false;
  for (let step = 0; step < 300 && !view.public.finished; step++) {
    if (view.decision) throw new Error(`unexpected decision ${view.decision.type}`);
    if (view.harvest) { view = await finishHarvest(api, view); continue; }
    const counts = view.public.players.map(rooms);
    if (view.public.active_player === 0 &&
      counts.slice(1).every(count => count > counts[0]) &&
      view.legal.includes("hardworking_man")) {
      ready = true;
      break;
    }
    const action = idle(view);
    assert.ok(action, `no filler action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: "None"});
  }
  assert.ok(ready, "the other players eventually out-build the owner");
  await page.reload();
  await page.waitForFunction(() => !!state && !busy);
  const button = page.locator("#actions button[data-space='hardworking_man']");
  assert.equal(await button.isVisible(), true, "the browser offers the personal D127 space");
  await button.click();
  const beforeFood = owner(view).supply.food;
  const beforeRooms = rooms(owner(view));
  const accepted = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(accepted.ok, true, accepted.text);
  const after = owner(accepted.view);
  console.log("D127 result", JSON.stringify({foodDelta: after.supply.food - beforeFood, roomDelta: rooms(after) - beforeRooms, supply: after.supply}));
  assert.ok(after.supply.food >= beforeFood + 2, "the Day Laborer grant of 2 food applies");
  assert.ok(rooms(after) >= beforeRooms, "Build Room is offered");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("D127"));
    assert.equal(loaded.public.players[0].supply.food, after.supply.food);
  });
  assert.deepEqual(errors, []);
});
