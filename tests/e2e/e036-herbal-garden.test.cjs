"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {connectBrowser} = require("./support/browser.cjs");
const {
  BASE, apiFor, dealWithCards, drive, idleAction, owner, playMinorWithUi,
  reload, woodAction,
} = require("./support/web-card-batch.cjs");

test("E036: pay one wood at Meeting Place and require an empty pasture", {timeout: 180000}, async t => {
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
    cardIds: ["E036"],
    definitions: {
      E036: {
        id: "E036", kind: "minor_improvement", cost: [["wood", 1]], points: 2,
        effects: [{Passive: {rule: "require_empty_pasture"}}],
      },
    },
  });
  const view = await drive(
    api,
    deal.view,
    current => owner(current).pastures.length > 0 &&
      owner(current).supply.wood >= 1 && current.legal.includes("meeting_place"),
    current => {
      if (current.legal.includes("fencing") && owner(current).pastures.length === 0 &&
          owner(current).supply.wood >= 4) {
        return ["fencing", {Fence: {pastures: [[2]]}}];
      }
      return woodAction(current) ?? idleAction(current);
    },
  );
  await reload(page);
  const before = owner(view);
  const played = await playMinorWithUi(page, "E036");
  const after = owner(played);
  assert.equal(played.decision, null);
  assert.ok(after.played_cards.includes("E036"));
  assert.equal(after.supply.wood, before.supply.wood - 1, "E036 costs exactly one wood");
  assert.equal(after.pastures.length, before.pastures.length);
  assert.equal(after.must_have_empty_pasture, 1, "one pasture must stay empty until game end");
  assert.equal(played.hand.includes("E036"), false);
  assert.deepEqual(errors, []);
});
