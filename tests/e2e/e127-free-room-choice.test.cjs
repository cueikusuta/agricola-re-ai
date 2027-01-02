"use strict";
const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveQuiet, fieldCount, finishHarvest, openHand, playOccupation, richOccupation, start,
} = require("./support/verify-batch25.cjs");
const {BASE, loadSaveText} = require("./support/verify-batch2.cjs");

const CARD = "E127", SETUP = "E2E_SETUP_E127_TRUE";
const owner = v => v.public.players[0];
const rooms = p => p.farm.filter(c => c.tile === "Room").length;
const ready = (v, space) => v.legal.includes(space) && v.public.active_player === 0 &&
  v.public.workers_placed[0] === 0 && !v.harvest && !v.decision;

async function reject(ctx, payload) {
  const read = async () => (await ctx.page.request.get(new URL("/api/state", BASE).href)).json();
  const before = await read();
  const response = await ctx.page.request.post(new URL("/api/decision", BASE).href, {data: payload});
  assert.equal(response.ok(), false, "invalid free room decision rejects");
  assert.deepEqual(await read(), before);
}

for (const mode of ["accept", "decline", "below_threshold"]) {
  test("E127: " + mode + " real Web free room and canonical replay", {timeout: 360000}, async t => {
    const ctx = await start(t, {
      players: 2, cardIds: [CARD, SETUP],
      definitions: {[SETUP]: richOccupation(SETUP, [], {grain: 10, vegetable: 5, food: 30})},
    });
    let v = await openHand(ctx, SETUP, CARD);
    const qualifying = mode !== "below_threshold";
    if (qualifying) {
      // Build a real connected five-field area away from the starting
      // house (0/5) so there are still several legal room sites.
      for (const cell of [14, 13, 12, 11, 9]) {
        v = await driveQuiet(ctx.api, v, x => ready(x, "farmland"));
        assert.equal(owner(v).farm[cell].tile, "Empty");
        v = await ctx.api("/api/play", {space: "farmland", detail: {Plow: {cell}}});
      }
    }
    v = await driveQuiet(ctx.api, v, x => ready(x, "lessons") && x.hand.includes(CARD));
    const before = owner(v);
    assert.equal(fieldCount(before), qualifying ? 5 : 0);
    assert.ok(before.supply.grain >= 8 && before.supply.vegetable >= 4);
    assert.equal(rooms(before), 2);
    const beforeSupply = {...before.supply};
    v = await playOccupation(ctx, CARD);
    if (qualifying) {
      assert.equal(v.decision?.type, "after_worker_optional");
      assert.equal(v.decision.source_card, CARD);
      assert.equal(v.decision.action, "optional_free_room");
      const sites = v.decision.room_sites;
      assert.ok(sites.length >= 2, "actual choice of room locations");
      for (const site of sites) {
        assert.equal(before.farm[site].tile, "Empty");
        assert.equal(before.farm[site].stable, false);
        const row = Math.floor(site / 5), col = site % 5;
        assert.ok(before.farm.some((c, i) => c.tile === "Room" &&
          Math.abs(Math.floor(i / 5) - row) + Math.abs(i % 5 - col) === 1));
      }
      assert.equal(rooms(owner(v)), 2, "nothing is built until the owner decides");
      const id = v.decision.decision_id;
      await reject(ctx, {decision_id: id, confirmed: true});
      await reject(ctx, {decision_id: id, confirmed: true, room_site: 14});
      await reject(ctx, {decision_id: id + 1, confirmed: true, room_site: sites[0]});
      const site = sites.at(-1);
      assert.notEqual(site, sites[0]);
      await ctx.reload();
      const [sent, applied] = await Promise.all([
        ctx.page.waitForRequest(r => r.method() === "POST" && new URL(r.url()).pathname === "/api/decision"),
        ctx.uiPost("/api/decision", () => ctx.page.locator(mode === "accept" ? "#e127Room_" + site : "#e127Decline").click()),
      ]);
      assert.equal(applied.ok, true, applied.text);
      assert.equal(sent.postDataJSON().confirmed, mode === "accept");
      assert.equal(sent.postDataJSON().room_site, mode === "accept" ? site : undefined);
      v = applied.view;
      assert.equal(v.decision, null);
      assert.equal(owner(v).farm[sites[0]].tile, "Empty", "not a forced first site");
      assert.equal(owner(v).farm[site].tile, mode === "accept" ? "Room" : "Empty");
      await reject(ctx, {decision_id: id, confirmed: true, room_site: site});
    } else {
      assert.equal(v.decision, null, "two maxed categories cannot offer the room");
    }
    assert.ok(owner(v).played_cards.includes(CARD));
    assert.equal(rooms(owner(v)), mode === "accept" ? 3 : 2);
    assert.equal(owner(v).family, before.family);
    for (const g of ["wood", "clay", "reed", "stone"]) {
      assert.equal(owner(v).supply[g], beforeSupply[g], "free room never charges " + g);
    }
    v = await finishHarvest(ctx.api, v);
    const saved = (await ctx.api("/api/save", {})).save_text;
    assert.deepEqual((await loadSaveText(ctx, saved)).public, v.public);
    assert.equal((await ctx.api("/api/save", {})).save_text, saved);
    assert.deepEqual(ctx.errors, []);
  });
}
