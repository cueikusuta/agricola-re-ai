"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {connectBrowser} = require("./support/browser.cjs");
const {
  BASE, apiFor, dealWithCards, drive, idleAction, owner, placeWorkerWithUi,
  playMinorWithUi, reload, woodAction,
} = require("./support/web-card-batch.cjs");

test("E033: play at Meeting Place and gain a bonus point from Reed Bank", {timeout: 240000}, async t => {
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
    cardIds: ["E033"],
    definitions: {
      E033: {
        id: "E033", kind: "minor_improvement", cost: [], points: 1,
        effects: [
          {Passive: {rule: "disable_one_stable_pasture"}},
          {AfterWorkerBonusPoints: {space: "reed_bank", amount: 1}},
        ],
      },
    },
  });
  const stableCell = view =>
    owner(view).farm.findIndex(cell => cell.stable);
  const setup = await drive(
    api,
    deal.view,
    current => owner(current).pastures.length > 0 &&
      owner(current).played_cards.length === 0 &&
      current.legal.includes("meeting_place"),
    current => {
      const player = owner(current);
      const cell = stableCell(current);
      if (cell < 0) {
        if (player.supply.reed < 1 && current.legal.includes("reed_bank")) {
          return ["reed_bank", "None"];
        }
        if (player.supply.wood < 2) return woodAction(current) ?? idleAction(current);
        const cells = current.detail_hints?.farm_expansion?.stable_cells ?? [];
        if (current.legal.includes("farm_expansion") && cells.length) {
          return ["farm_expansion", {Build: {rooms: [], stables: [cells[0]]}}];
        }
        return idleAction(current);
      }
      if (player.pastures.length === 0) {
        if (player.supply.wood < 4) return woodAction(current) ?? idleAction(current);
        if (current.legal.includes("fencing")) {
          return ["fencing", {Fence: {pastures: [[cell]]}}];
        }
        return idleAction(current);
      }
      return idleAction(current, ["meeting_place"]);
    },
  );
  await reload(page);
  const beforePlay = owner(setup);
  const played = await playMinorWithUi(page, "E033");
  const afterPlay = owner(played);
  assert.equal(played.decision, null);
  assert.ok(afterPlay.played_cards.includes("E033"));
  assert.equal(afterPlay.supply.reed, beforePlay.supply.reed, "E033 has no play cost");
  assert.equal(afterPlay.must_have_empty_stable_pasture, true);
  assert.equal(played.hand.includes("E033"), false);

  const ready = await drive(
    api,
    played,
    current => current.legal.includes("reed_bank"),
    current => idleAction(current, ["reed_bank"]),
  );
  await reload(page);
  const beforeReed = owner(ready);
  const pile = ready.public.accumulations.reed_bank;
  const taken = await placeWorkerWithUi(page, "reed_bank");
  const afterReed = owner(taken);
  assert.equal(taken.decision, null);
  assert.equal(afterReed.supply.reed, beforeReed.supply.reed + pile);
  assert.equal(afterReed.bonus_points ?? 0, (beforeReed.bonus_points ?? 0) + 1,
    "taking reed from Reed Bank awards one bonus point");
  assert.deepEqual(errors, []);
});
