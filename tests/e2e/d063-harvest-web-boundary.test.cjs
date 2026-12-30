"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {driveUntil, finishHarvest, playMinor, playOccupation, saveReload, setupOccupation, start} =
  require("./support/verify-batch7.cjs");
const {openHarvestEditor, confirmHarvestUi} = require("./support/verify-batch15.cjs");
const owner = v => v.public.players[0];
const ready = (v, s) => v.public.active_player === 0 && v.public.workers_placed[0] === 0 &&
  v.legal.includes(s) && !v.decision && !v.harvest;
const orthogonal = (a,b) => Math.abs(Math.floor(a/5)-Math.floor(b/5)) + Math.abs(a%5-b%5) === 1;
const touchesHouse = (p, cell) => p.farm.some((c, i) => c.tile === "Room" && orthogonal(i, cell));

const CARD = "D063", COST = 0;
const QUIET = ["reed_bank", "clay_pit", "forest", "grain_seeds", "western_quarry", "eastern_quarry"];
// Choose two house-adjacent fields for positive. In negative, leave the
// first house-adjacent field fallow and sow a non-adjacent neighboring tile.
const PICK_FIELD = (p, legal, i, positive) =>
  legal.find(cell => touchesHouse(p, cell) === (positive || i === 0));
const PLANTS = (cells, positive) => positive ? [[cells[0], "grain"], [cells[1], "vegetable"]] :
  [[cells[1], "grain"]];
function ASSERT_EFFECT(pre, preview, cells, plants, positive) {
  assert.equal(plants.filter(([cell]) => touchesHouse(pre, cell)).length, positive ? 2 : 0);
  assert.equal(preview.supply.food - pre.supply.food, positive ? 2 : 0,
    "one food per harvested neighboring tile, not just last crop");
  if (!positive) assert.equal(pre.farm[cells[0]].tile.Field.remaining, 0, "fallow neighbor gives nothing");
}

for (const positive of [true, false]) {
  test(CARD + ": legal browser crop harvest boundary " + (positive ? "positive" : "negative") +
    ", feeding and canonical replay", {timeout: 360000}, async t => {
    const setup = "E2E_SETUP_" + CARD;
    const ctx = await start(t, {players: 2, cardIds: [CARD, setup],
      definitions: {[setup]: setupOccupation(setup, {food: 30, grain: 3, vegetable: 1, wood: 3})}});
    const quiet = v => {
      const id = QUIET.find(s => v.legal.includes(s));
      return id ? [id, "None"] : null;
    };
    let view = await driveUntil(ctx.api, ctx.view, v => ready(v, "lessons"), quiet);
    view = await playOccupation(ctx, setup);
    view = await driveUntil(ctx.api, view, v => ready(v, "meeting_place"), quiet);
    const beforeWood = owner(view).supply.wood;
    view = await playMinor(ctx, CARD);
    assert.ok(owner(view).played_cards.includes(CARD));
    assert.equal(owner(view).supply.wood, beforeWood - COST);
    const cells = [];
    for (let i = 0; i < 2; i++) {
      view = await driveUntil(ctx.api, view, v => ready(v, "farmland") &&
        (v.detail_hints?.farmland?.plow_cells ?? []).length > 0, quiet);
      const legal = view.detail_hints.farmland.plow_cells;
      const cell = PICK_FIELD(owner(view), legal, i, positive);
      assert.ok(Number.isInteger(cell) && !cells.includes(cell), "legal field geometry");
      await ctx.reload();
      await ctx.openSpace("farmland");
      await ctx.page.locator("#cell").fill(String(cell));
      const plowed = await ctx.uiPost("/api/play", () => ctx.page.locator("#confirm").click());
      assert.equal(plowed.ok, true, plowed.text);
      view = plowed.view;
      assert.ok(owner(view).farm[cell].tile.Field);
      cells.push(cell);
    }
    view = await driveUntil(ctx.api, view, v => ready(v, "grain_utilization"), quiet);
    await ctx.reload();
    await ctx.openSpace("grain_utilization");
    const plants = PLANTS(cells, positive);
    await ctx.page.locator("#plants").fill(plants.map(([cell, crop]) =>
      cell + ":" + (crop === "grain" ? "小麦" : "野菜")).join(","));
    const planted = await ctx.uiPost("/api/play", () => ctx.page.locator("#confirm").click());
    assert.equal(planted.ok, true, planted.text);
    view = planted.view;
    for (const [cell, crop] of plants) {
      assert.equal(owner(view).farm[cell].tile.Field.crop, crop);
      assert.equal(owner(view).farm[cell].tile.Field.remaining, crop === "grain" ? 3 : 2);
    }
    for (let i = 0; i < 120 && !view.harvest; i++) {
      assert.equal(view.decision, null);
      assert.equal(view.public.finished, false);
      const action = quiet(view);
      assert.ok(action);
      view = await ctx.api("/api/play", {space: action[0], detail: action[1]});
    }
    assert.equal(view.harvest?.phase, "feeding");
    const pre = owner(view);
    const preview = view.harvest.preview.players[0];
    for (const [cell, crop] of plants) {
      assert.equal(pre.farm[cell].tile.Field.remaining, crop === "grain" ? 3 : 2);
      assert.equal(preview.farm[cell].tile.Field.remaining, crop === "grain" ? 2 : 1,
        "one unit actually harvested from every planted tile");
    }
    ASSERT_EFFECT(pre, preview, cells, plants, positive);
    const owed = preview.family * 2;
    assert.ok(preview.supply.food >= owed);
    await openHarvestEditor(ctx.page);
    const fed = await confirmHarvestUi(ctx.page);
    assert.equal(fed.ok, true, fed.text);
    const done = await finishHarvest(ctx.api, fed.view);
    assert.equal(done.harvest ?? null, null);
    assert.equal(owner(done).supply.food, preview.supply.food - owed);
    assert.equal(owner(done).supply.grain, preview.supply.grain);
    const raw = JSON.parse((await ctx.api("/api/save", {})).save_text);
    assert.ok(raw.game.log.integrity_hash);
    await saveReload(ctx, loaded => assert.deepEqual(loaded.public, done.public));
    const after = JSON.parse((await ctx.api("/api/save", {})).save_text);
    assert.equal(after.game.log.integrity_hash, raw.game.log.integrity_hash);
    assert.deepEqual(ctx.errors, []);
  });
}
