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
