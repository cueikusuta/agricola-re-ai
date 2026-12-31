"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  checkPrice,
  harvestStep,
  openWork,
  post,
  preview,
  reloadGame,
  resolve,
  save,
  startSession,
  tender,
} = require("./support/b145-brushwood.cjs");

test("B145: choose how to pay for each room or renovation", async t => {
  const run = await startSession(t);

  for (const [saveId, sites, mode, expected] of [
    ["one", [1], ["wood"], [0, 1]],
    ["two", [1, 6], ["reed", "reed"], [2, 0]],
    ["two", [1, 6], ["reed", "wood"], [1, 2]],
    ["two", [1, 6], ["wood", "reed"], [1, 2]],
    ["two", [1, 6], ["wood", "wood"], [0, 4]],
  ]) {
    await run("増築 " + mode.join("/"), saveId, async (page, v, save0) => {
      const quote = v.detail_hints.farm_expansion.payment;
      assert.equal(quote.reed, 2);
      await openWork(page, "farm_expansion");
      if (saveId === "one") {
        await page.locator('#farmPicker [data-cell="1"]').click();
        assert.equal(await page.locator("#roomTender1").inputValue(), "");
        // Six wood and one reed are enough only with explicit substitution.
        const detail = {Build: {rooms: sites, stables: []}};
        assert.equal((await post(page, "/api/play", {space: "farm_expansion", detail})).ok(), false);
        assert.equal(await save(page), save0);
      } else {
        await page.locator("#rooms").fill(sites.join(","));
      }
      for (const [k, id] of sites.entries()) {
        const field = page.locator("#roomTender" + id);
        await checkPrice(field, "木5", 2, quote.ordinary);
        await field.selectOption(mode[k]);
      }
      await preview(page, v);
      const next = await resolve(page);
      const actor = next.public.players[0];
      assert.deepEqual(tender(actor), expected);
      for (const id of sites) assert.equal(actor.farm[id].tile, "Room");
      await reloadGame(page, next);
    });
  }

  for (const [id, space] of [["house", "house_redevelopment"], ["farm", "farm_redevelopment"]]) {
    for (const mode of ["reed", "wood"]) {
      await run(space + " " + mode, id, async (page, v) => {
        const before = v.public.players[0];
        const quote = v.detail_hints[space].payment;
        assert.deepEqual([quote.material, quote.amount, quote.reed, quote.wood], ["clay", 2, 1, 1]);
        await openWork(page, space);
        const field = page.locator("#renovationTender");
        assert.equal(await field.inputValue(), "reed");
        await checkPrice(field, "粘土2", 1, true);
        await field.selectOption(mode);
        await preview(page, v);
        let next = await resolve(page);
        if (next.harvest) {
          await harvestStep(page);
          next = await harvestStep(page);
        }
        const actor = next.public.players[0];
        assert.equal(actor.house, "clay");
        assert.equal(actor.supply.clay, before.supply.clay - 2);
        assert.deepEqual(tender(actor), [
          before.supply.wood - Number(mode === "wood"),
          before.supply.reed - Number(mode === "reed"),
        ]);
        await reloadGame(page, next);
      });
    }
  }
});
