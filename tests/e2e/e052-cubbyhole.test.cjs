"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playOccupation, richOccupation, saveReload, start,
} = require("./support/verify-batch23.cjs");

for (const space of ["meeting_place", "family_growth_with_room"]) {
  for (const [option, material] of [[0, "wood"], [1, "clay"]]) {
    test(`E052: ${space} charges reed and ${material}`, {timeout: 300000}, async t => {
      const setup = "E2E_SETUP_E052_PAYMENT";
      const ctx = await start(t, {
        players: 2, cardIds: ["E052", setup], definitions: {[setup]: richOccupation(setup)},
      });
      const {api, page} = ctx;
      await driveUntil(api, ctx.view, v => v.legal.includes("lessons") &&
        v.public.workers_placed[0] === 0 && v.hand.includes(setup), idle);
      let view = await playOccupation(ctx, setup);
      const growth = space === "family_growth_with_room";
      if (growth) {
        view = await driveUntil(api, view, v => v.legal.includes("farm_expansion") &&
          v.detail_hints?.farm_expansion?.room_cells?.length, idle);
        const cell = view.detail_hints.farm_expansion.room_cells[0];
        view = await api("/api/play", {
          space: "farm_expansion", detail: {Build: {rooms: [cell], stables: []}},
        });
      }
      view = await driveUntil(api, view, v => v.legal.includes(space) &&
        v.public.workers_placed[0] === 0 && v.hand.includes("E052"), idle);
      const before = view.public.players[0];
      await ctx.reload();
      await ctx.openSpace(space);
      await page.locator("#minor").selectOption("E052");
      const payment = page.locator("#coopPayment");
      assert.equal(await payment.isVisible(), true);
      assert.deepEqual(await payment.locator("option").allTextContents(),
        ["資材を選ぶ", "葦1＋木1", "葦1＋粘土1"]);
      assert.equal(await payment.inputValue(), "");
      await payment.selectOption(String(option));
      const sent = page.waitForRequest(r => new URL(r.url()).pathname === "/api/play" && r.method() === "POST");
      const played = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
      assert.equal(played.ok, true, played.text);
      assert.deepEqual((await sent).postDataJSON().detail, {PlayMinorChoice: {card_id: "E052", option}});
      const after = played.view.public.players[0];
      assert.ok(after.played_cards.includes("E052"));
      assert.equal(after.family, before.family + Number(growth));
      assert.equal(after.card_points, before.card_points + 1);
      for (const good of ["reed", "wood", "clay"]) {
        assert.equal(after.supply[good], before.supply[good] - Number(good === "reed" || good === material));
      }
      await saveReload(ctx, loaded => assert.deepEqual(loaded.public, played.view.public));
      assert.deepEqual(ctx.errors, []);
    });
  }
}

test("E052: actual stable and two-room construction, two feeding payments and non-consuming replay", {
  timeout: 300000,
}, async t => {
  const setup = "E2E_SETUP_E052_RECEIPTS";
  const ctx = await start(t, {
    players: 2, cardIds: ["E052", setup],
    definitions: {[setup]: richOccupation(setup, [], {food: 30, wood: 30, reed: 12})},
  });
  const {api, page} = ctx;
  const owner = v => (v.public ?? v).players[0];
  const counter = v => (v.public ?? v).card_accumulations?.["0"]?.E052?.food ?? 0;
  const rooms = v => owner(v).farm.filter(c => c.tile === "Room" || c.tile?.Room !== undefined).length;
  const stables = v => owner(v).farm.filter(c => c.stable).length;
  const quiet = v => {
    const space = ["forest", "clay_pit", "reed_bank", "grain_seeds", "vegetable_seeds",
      "western_quarry", "eastern_quarry"].find(s => v.legal.includes(s));
    return space ? [space, "None"] : null;
  };
  let view = await driveUntil(api, ctx.view, v => v.legal.includes("lessons") &&
    v.public.workers_placed[0] === 0 && v.hand.includes(setup), idle);
  view = await playOccupation(ctx, setup);
  view = await driveUntil(api, view, v => v.legal.includes("meeting_place") &&
    v.public.workers_placed[0] === 0 && v.hand.includes("E052"), idle);
  await ctx.reload();
  await ctx.openSpace("meeting_place");
  await page.locator("#minor").selectOption("E052");
  await page.locator("#coopPayment").selectOption("0");
  const paid = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(paid.ok, true, paid.text);
  view = paid.view;
  assert.ok(owner(view).played_cards.includes("E052"));
  assert.equal(counter(view), 0, "no retroactive stored food");

  const expansion = v => v.legal.includes("farm_expansion") &&
    v.public.workers_placed[0] === 0;
  async function build(roomCells, stableCells) {
    await ctx.reload();
    await ctx.openSpace("farm_expansion");
    await page.locator("#rooms").fill(roomCells.join(","));
    await page.locator("#stables").fill(stableCells.join(","));
    const sent = page.waitForRequest(r => new URL(r.url()).pathname === "/api/play" &&
      r.method() === "POST");
    const built = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
    assert.equal(built.ok, true, built.text);
    assert.deepEqual((await sent).postDataJSON().detail, {
      Build: {rooms: roomCells, stables: stableCells},
    });
    return built.view;
  }
  view = await driveUntil(api, view, v => expansion(v) &&
    v.detail_hints?.farm_expansion?.stable_cells?.length, quiet);
  const stable = view.detail_hints.farm_expansion.stable_cells.find(cell =>
    !(view.detail_hints.farm_expansion.room_cells ?? []).includes(cell));
  assert.ok(Number.isInteger(stable), "keep both adjacent room candidates available");
  const oldStables = stables(view);
  view = await build([], [stable]);
  assert.equal(stables(view), oldStables + 1);
  assert.equal(counter(view), 0, "stable-only construction does not place food");

  view = await driveUntil(api, view, v => expansion(v) &&
    (v.detail_hints?.farm_expansion?.room_cells?.length ?? 0) >= 2, quiet);
  const cells = view.detail_hints.farm_expansion.room_cells.slice(0, 2);
  const oldRooms = rooms(view);
  const preBuild = {...owner(view).supply};
  view = await build(cells, []);
  assert.equal(rooms(view), oldRooms + 2);
  assert.equal(owner(view).supply.wood, preBuild.wood - 10);
  assert.equal(owner(view).supply.reed, preBuild.reed - 4);
  assert.equal(counter(view), 2, "two actually built rooms place two food");
  assert.equal(owner(view).supply.food, preBuild.food, "stored food is not yet in supply");
  view = await saveReload(ctx, loaded => {
    assert.equal(counter(loaded), 2);
    assert.equal(rooms(loaded), oldRooms + 2);
  });

  for (let harvest = 0; harvest < 2; harvest++) {
    let beforeFood;
    for (let step = 0; !view.harvest && step < 160; step++) {
      assert.equal(view.decision, null);
      assert.equal(view.public.finished, false);
      beforeFood = owner(view).supply.food;
      const action = quiet(view);
      assert.ok(action, "a non-food action remains legal");
      view = await api("/api/play", {space: action[0], detail: action[1]});
      if (!view.harvest) assert.equal(owner(view).supply.food, beforeFood);
    }
    assert.equal(view.harvest?.phase, "feeding");
    const preview = view.harvest.preview;
    assert.equal(counter(preview), 2);
    assert.equal(owner(preview).supply.food, beforeFood + 2,
      "feeding preview credits the two stored food without consuming them");
    const owed = owner(preview).family * 2;
    assert.ok(owner(preview).supply.food >= owed);
    const expected = owner(preview).supply.food - owed;
    await ctx.reload();
    await page.getByRole("button", {name: "収穫の詳細を指定", exact: true}).click();
    const fed = await ctx.uiPost("/api/harvest", () => page.locator("#confirm").click());
    assert.equal(fed.ok, true, fed.text);
    assert.equal(fed.view.harvest?.phase, "breeding");
    assert.equal(owner(fed.view.harvest.preview).supply.food, expected);
    assert.equal(counter(fed.view.harvest.preview), 2);
    view = await require("./support/verify-batch7.cjs").finishHarvest(api, fed.view);
    assert.equal(owner(view).supply.food, expected);
    assert.equal(counter(view), 2, "the card retains its two-food pot for the next harvest");
    const saved = JSON.parse((await api("/api/save", {})).save_text);
    view = await saveReload(ctx, loaded => {
      assert.equal(counter(loaded), 2);
      assert.equal(owner(loaded).supply.food, expected);
    });
    assert.equal(JSON.parse((await api("/api/save", {})).save_text).game.log.integrity_hash,
      saved.game.log.integrity_hash);
  }
  assert.deepEqual(ctx.errors, []);
});
