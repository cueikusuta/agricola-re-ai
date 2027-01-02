"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {connectBrowser} = require("./support/browser.cjs");
const {
  BASE, apiFor, dealWithCards, drive, finishHarvestApi, idleAction, owner,
  playOccupationWithUi, reload,
} = require("./support/web-card-batch.cjs");

test("E160: another player's Fishing grants extra food and one vegetable", {timeout: 180000}, async t => {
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
    cardIds: ["E160"],
    definitions: {
      E160: {
        id: "E160", kind: "occupation", cost: [], points: 0,
        effects: [{OtherPlayerReactionCard: {kind: "e160_kelp_gatherer"}}],
      },
    },
  });
  const ready = await drive(
    api,
    deal.view,
    current => current.legal.includes("lessons"),
    current => idleAction(current, ["lessons", "fishing"]),
  );
  await reload(page);
  const beforePlay = owner(ready);
  const played = await playOccupationWithUi(page, "E160");
  const afterPlay = owner(played);
  assert.equal(played.decision, null);
  assert.ok(afterPlay.played_cards.includes("E160"));
  assert.equal(afterPlay.supply.vegetable, beforePlay.supply.vegetable,
    "E160 itself grants no vegetable");
  assert.equal(played.hand.includes("E160"), false);

  let view = played;
  let verified = false;
  for (let step = 0; step < 80 && !verified; step++) {
    if (view.harvest) {
      view = await finishHarvestApi(api, view);
      continue;
    }
    assert.equal(view.decision, null, "no other card decision should appear in this deck");
    assert.equal(view.public.finished, false, "CPU should use Fishing before the game ends");
    const action = idleAction(view, ["fishing", "vegetable_seeds", "lessons", "meeting_place"]);
    assert.ok(action, `a safe human action at round ${view.public.round}`);
    const before = view;
    view = await api("/api/play", {space: action[0], detail: "None"});
    const latest = view.last_actions?.[0];
    if (latest && latest.player !== 0 && latest.space === "fishing") {
      const fishingPile = before.public.accumulations.fishing ?? 0;
      assert.equal(view.public.players[1].supply.food,
        before.public.players[1].supply.food + fishingPile + 1,
        "the other player gets one extra food from Fishing");
      assert.equal(owner(view).supply.vegetable,
        owner(before).supply.vegetable + 1,
        "the E160 owner gains one vegetable from another player's Fishing");
      verified = true;
    }
  }
  assert.equal(verified, true, "another player should use Fishing during the game");
  assert.deepEqual(errors, []);
});
