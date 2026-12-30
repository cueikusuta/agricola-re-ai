"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playMinor, playOccupation, richOccupation, safe, start,
} = require("./support/verify-batch23.cjs");

// E039 絵筆 (Paintbrush): minor improvement, cost 1 wood, prerequisite 1 boar,
// 0 printed points. At each harvest, may turn exactly 1 clay into 2 food or 1
// bonus point.
test("E039: the harvest feeding form offers the 1 clay for 2 food / 1 point choice", {
  timeout: 300000,
  todo: "収穫の食料供給フェイズのWebフォームにE039の「レンガ1→食料2／ボーナス1点」選択が無い",
}, async t => {
  const setup = richOccupation("E2E_SETUP_E039", [
    {OnPlayGainAnimal: {animal: "boar", amount: 1}},
  ]);
  const ctx = await start(t, {
    players: 2,
    cardIds: ["E039", "E2E_SETUP_E039"],
    definitions: {E2E_SETUP_E039: setup},
  });
  const {api, page, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && v.hand.includes("E2E_SETUP_E039"),
    idle, 400);
  view = await playOccupation(ctx, "E2E_SETUP_E039");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      !v.decision && !v.harvest && v.hand.includes("E039"),
    idle, 600);
  const before = view.public.players[0];
  view = await playMinor(ctx, "E039");
  assert.ok(view.public.players[0].played_cards.includes("E039"));
  assert.equal(view.public.players[0].supply.wood, before.supply.wood - 1, "pays 1 wood");

  let current = view;
  for (let step = 0; step < 500; step++) {
    if (current.decision) throw new Error(`unexpected decision ${current.decision.type}`);
    if (current.harvest) {
      if (current.harvest.phase === "feeding") break;
      current = await api("/api/harvest", {breeding: {births: []}});
      continue;
    }
    assert.equal(current.public.finished, false, "the game ended before a harvest feeding phase");
    const action = safe(current);
    assert.ok(action, `no safe action at round ${current.public.round}`);
    current = await api("/api/play", {space: action[0], detail: action[1]});
  }
  assert.equal(current.harvest?.phase, "feeding");

  await page.reload();
  await page.waitForFunction(() => state?.harvest?.phase === "feeding" && !busy);
  await page.locator("#actions").getByRole("button", {name: "収穫の詳細を指定", exact: true}).click();
  await page.waitForSelector("#editor[open]");
  const editor = page.locator("#editor");
  assert.match(await editor.textContent(), /絵筆|E039/,
    "the feeding form shows the Paintbrush clay exchange");
  const choice = editor.locator("[id*='e039'], [name*='e039']").first();
  assert.equal(await choice.count() > 0, true, "the Paintbrush exchange control is present");
  assert.deepEqual(errors, []);
});
