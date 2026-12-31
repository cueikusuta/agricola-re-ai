"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {connectBrowser} = require("./support/browser.cjs");
const {
  BASE, apiFor, buildFenceWithUi, dealWithCards, drive, idleAction,
  owner, playMinorWithUi, reload, woodAction,
} = require("./support/web-card-batch.cjs");

test("E016: free outer-edge fences through the browser fence editor", {timeout: 180000}, async t => {
  const chrome = process.env.AGRICOLA_CHROME_BIN;
  const browser = await connectBrowser({
    ...(chrome ? {executablePath: chrome} : {channel: "chrome"}), headless: true,
  });
  t.after(() => browser.close());
  const page = await browser.newPage({locale: "ja-JP", viewport: {width: 1280, height: 850}});
  const errors = [];
  page.on("pageerror", error => errors.push(error.message));
  const api = apiFor(page);
  await page.goto(BASE);
  await page.waitForFunction(() => state !== null && !busy);

  const deal = await dealWithCards(api, {
    players: 2,
    cardIds: ["E016"],
    definitions: {
      E016: {
        id: "E016", kind: "minor_improvement", cost: [], points: 0,
        effects: [{Passive: {rule: "free_outer_edge_fences"}}],
      },
    },
  });
  let view = await drive(
    api,
    deal.view,
    current => current.legal.includes("meeting_place"),
    current => idleAction(current),
  );
  await reload(page);
  const beforePlay = owner(view);
  const played = await playMinorWithUi(page, "E016");
  assert.equal(played.decision, null);
  assert.ok(owner(played).played_cards.includes("E016"));
  assert.equal(owner(played).supply.wood, beforePlay.supply.wood, "E016 has no play cost");
  assert.equal(owner(played).free_outer_edge_fences, true);

  view = await drive(
    api,
    played,
    current => owner(current).supply.wood >= 4 &&
      current.legal.includes("fencing") && owner(current).pastures.length === 0,
    current => owner(current).supply.wood < 4
      ? woodAction(current) ?? idleAction(current)
      : idleAction(current),
  );
  await reload(page);
  const beforeFence = owner(view).supply;
  const fenced = await buildFenceWithUi(page, "13,14");
  const after = owner(fenced);
  assert.equal(fenced.decision, null);
  assert.equal(after.pastures.length, 1);
  assert.equal(after.fences.length, 6, "the two-cell outer pasture has six fence segments");
  assert.equal(after.supply.wood, beforeFence.wood - 3,
    "only the three non-perimeter edges cost wood for E016");
  assert.equal(after.free_outer_edge_fences, true);
  assert.deepEqual(errors, []);
});
