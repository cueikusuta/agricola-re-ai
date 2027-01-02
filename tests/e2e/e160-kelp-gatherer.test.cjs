"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {connectBrowser} = require("./support/browser.cjs");
const {
  BASE, apiFor, dealWithCards, drive, finishHarvestApi, idleAction, owner,
  placeWorkerWithUi, playOccupationWithUi, reload, state,
} = require("./support/web-card-batch.cjs");

const E160_DEF = {
  id: "E160",
  kind: "occupation",
  cost: [],
  points: 0,
  effects: [{OtherPlayerReactionCard: {kind: "e160_kelp_gatherer"}}],
};

async function openPage(t) {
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
  return {page, errors, api};
}

async function assertCanonicalSaveReplay(page, api, view, {expectNonEmptyReactionGuard = false} = {}) {
  const raw = (await api("/api/save", {})).save_text;
  const saved = JSON.parse(raw);
  assert.ok(saved.game.log.integrity_hash, "saved log carries an integrity hash");
  if (expectNonEmptyReactionGuard) {
    const uids = saved.game.public.reaction_execution_guard?.executed_action_uids;
    assert.ok(
      Array.isArray(uids) && uids.length > 0,
      "mid-round save retains reaction_execution_guard entries after E160 fired",
    );
  }
  const response = await page.request.post(new URL("/api/load", BASE).href, {
    headers: {"content-type": "application/json"},
    data: raw,
  });
  assert.ok(response.ok(), `/api/load: ${await response.text()}`);
  const loaded = await response.json();
  assert.deepEqual(loaded.public, view.public);
  const resaved = JSON.parse((await api("/api/save", {})).save_text);
  assert.deepEqual(resaved.game.public, saved.game.public);
  assert.equal(resaved.game.log.integrity_hash, saved.game.log.integrity_hash);
  await reload(page);
  assert.deepEqual((await state(page)).public, view.public);
}

test("E160: stays held out of the Web implemented deal pool for 2/3/4 players", {
  timeout: 120000,
}, async t => {
  const {errors, api} = await openPage(t);
  for (const players of [2, 3, 4]) {
    const view = await api("/api/new", {players, seed: 1, budget: 1, preset: "implemented"});
    assert.equal(
      view.card_definitions.some(card => card.id === "E160"),
      false,
      `E160 stays held out of the ${players}-player implemented pool`,
    );
  }
  assert.deepEqual(errors, []);
});

test("E160: UI play, owner/non-Fishing negatives, repeated other-player Fishing, and save/replay", {
  timeout: 180000,
}, async t => {
  const {page, errors, api} = await openPage(t);

  // E160 stays held out of preset:"implemented" (pinned above), so deal its
  // canonical definition through /api/new with inert filler cards.
  const deal = await dealWithCards(api, {
    players: 2,
    cardIds: ["E160"],
    definitions: {E160: E160_DEF},
  });
  const ready = await drive(
    api,
    deal.view,
    current => current.legal.includes("lessons"),
    current => idleAction(current, ["lessons", "fishing"]),
  );
  assert.equal(owner(ready).supply.vegetable, 0, "unplayed E160 grants no vegetable");

  await reload(page);
  const beforePlay = owner(ready);
  const played = await playOccupationWithUi(page, "E160");
  const afterPlay = owner(played);
  assert.equal(played.decision, null);
  assert.ok(afterPlay.played_cards.includes("E160"));
  assert.equal(afterPlay.supply.vegetable, beforePlay.supply.vegetable,
    "playing E160 itself grants no vegetable");
  assert.equal(afterPlay.supply.food, beforePlay.supply.food,
    "playing E160 itself grants no food");
  assert.equal(played.hand.includes("E160"), false);
  await assertCanonicalSaveReplay(page, api, played);

  let view = played;
  let ownerFishingVerified = false;
  let otherNonFishingVerified = false;
  let otherFishingCount = 0;
  let guardSaveChecked = false;
  for (let step = 0; step < 120 && !(ownerFishingVerified && otherNonFishingVerified && otherFishingCount >= 2); step++) {
    if (view.harvest) {
      view = await finishHarvestApi(api, view);
      continue;
    }
    assert.equal(view.decision, null, "no other card decision should appear in this deck");
    if (view.public.finished) break;

    // Exercise E160-owner once through the real browser UI.
    if (!ownerFishingVerified && view.legal.includes("fishing")) {
      const beforeOwner = view;
      const fishingPile = beforeOwner.public.accumulations.fishing ?? 0;
      await reload(page);
      view = await placeWorkerWithUi(page, "fishing");
      assert.equal(
        owner(view).supply.food,
        owner(beforeOwner).supply.food + fishingPile,
        "E160 owner gains no extra food from own Fishing",
      );
      assert.equal(
        owner(view).supply.vegetable,
        owner(beforeOwner).supply.vegetable,
        "E160 owner gains no vegetable from own Fishing",
      );
      ownerFishingVerified = true;
      if (!view.harvest) await assertCanonicalSaveReplay(page, api, view);
      continue;
    }

    const avoid = ["fishing", "vegetable_seeds", "lessons", "meeting_place"];
    const action = idleAction(view, avoid) ?? idleAction(view, ["fishing", "vegetable_seeds", "lessons"]);
    assert.ok(action, `a safe human action at round ${view.public.round}`);
    const before = view;
    view = await api("/api/play", {space: action[0], detail: "None"});
    const latest = view.last_actions?.[0];
    if (!latest || latest.player !== 1 || !latest.space) continue;

    const sameRoundSingleCpu =
      view.public.round === before.public.round
      && view.public.workers_placed[1] === before.public.workers_placed[1] + 1;
    const endedRoundSingleCpu =
      view.public.round === before.public.round + 1
      && view.public.workers_placed[1] === 0
      && before.public.workers_placed[1] === before.public.work_quota[1] - 1;
    const startedRoundSingleCpu =
      view.public.round === before.public.round + 1
      && view.public.workers_placed[1] === 1
      && before.public.workers_placed[1] === before.public.work_quota[1];

    if (latest.space !== "fishing" && sameRoundSingleCpu) {
      assert.equal(
        owner(view).supply.vegetable,
        owner(before).supply.vegetable,
        `other player using non-Fishing space (${latest.space}) grants no vegetable`,
      );
      otherNonFishingVerified = true;
      continue;
    }

    if (latest.space === "fishing" && (sameRoundSingleCpu || endedRoundSingleCpu || startedRoundSingleCpu)) {
      const refilled = startedRoundSingleCpu ? 1 : 0;
      const fishingPile = (before.public.accumulations.fishing ?? 0) + refilled;
      assert.equal(
        view.public.players[1].supply.food,
        before.public.players[1].supply.food + fishingPile + 1,
        `other player gets one extra food from Fishing (occurrence ${otherFishingCount + 1})`,
      );
      assert.equal(
        owner(view).supply.vegetable,
        owner(before).supply.vegetable + 1,
        `E160 owner gains one vegetable from another player's Fishing (occurrence ${otherFishingCount + 1})`,
      );
      otherFishingCount += 1;
      if (!view.harvest && sameRoundSingleCpu && !guardSaveChecked) {
        await assertCanonicalSaveReplay(page, api, view, {expectNonEmptyReactionGuard: true});
        guardSaveChecked = true;
      } else if (!view.harvest) {
        await assertCanonicalSaveReplay(page, api, view);
      }
    }
  }
  assert.equal(ownerFishingVerified, true, "E160 owner should test own Fishing once");
  assert.equal(otherNonFishingVerified, true, "other player should use a non-Fishing space");
  assert.ok(
    otherFishingCount >= 2,
    `expected another player to use Fishing at least twice, got ${otherFishingCount}`,
  );
  assert.equal(guardSaveChecked, true, "expected a mid-round save/replay check after E160 fired");
  assert.deepEqual(errors, []);
});
