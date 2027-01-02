"use strict";

// E056 ローマ土器 (Roman Pot) — real Web verification.
//
// Confirmed rule semantics (`data/bga-card-specs/E056.json`,
// `docs/rule-decisions.md` 2026-12-14):
// - on play: place 4 food from the general supply onto this card (the owner's
//   supply does not change);
// - at the start of each work phase, if the owner is last in turn order for
//   that round and the card holds at least 1 food, move 1 food from the card
//   to the owner's supply; an empty card moves nothing.
//
// Every game below is dealt through the normal `/api/new` entry point from the
// real card definitions; E056 is played through the rendered UI controls and
// rounds advance through the normal `/api/play` + `/api/harvest` routes.

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {connectBrowser} = require("./support/browser.cjs");
const {
  BASE,
  advanceUntil,
  apiFor,
  dealWithCards,
  finishHarvestApi,
  openSpace,
  owner,
  playMinorWithUi,
  reload,
  state,
  uiPost,
} = require("./support/card-batch1.cjs");

const chrome = process.env.AGRICOLA_CHROME_BIN;
const HARVEST_ROUNDS = new Set([4, 7, 9, 11, 13, 14]);
// Human idle actions for non-boundary turns. Meeting Place is never chosen
// here so the human cannot change the start player by accident.
const HUMAN_IDLE = [
  "day_laborer", "fishing", "grain_seeds", "forest", "clay_pit",
  "reed_bank", "copse", "grove", "hollow", "traveling_players",
];
// Food-neutral spaces: building resources or grain only. None of these games
// owns a cooking improvement, so grain never turns into food at harvest and
// the action itself leaves every seat's food unchanged.
const NEUTRAL_SPACES = [
  "grain_seeds", "forest", "clay_pit", "reed_bank", "copse", "grove", "hollow",
];

const cardStock = (view, seat = 0) =>
  view.public.card_accumulations?.[String(seat)]?.["E056"]?.food ?? 0;

const remainingPlacements = view =>
  view.public.work_quota.reduce(
    (sum, quota, seat) =>
      sum + Math.max(0, quota - view.public.workers_placed[seat]),
    0,
  );

const humanIdle = view => {
  const space = HUMAN_IDLE.find(id => view.legal.includes(id));
  return space ? [space, "None"] : null;
};

const neutralSpace = view => NEUTRAL_SPACES.find(id => view.legal.includes(id));

async function loadSaveText(page, saveText) {
  const response = await page.request.post(new URL("/api/load", BASE).href, {
    headers: {"content-type": "application/json"},
    data: saveText,
  });
  const text = await response.text();
  assert.equal(response.ok(), true, `/api/load: ${text.slice(0, 400)}`);
  await reload(page);
  return JSON.parse(text);
}

test("E056 Roman Pot Web verification", {timeout: 900000}, async t => {
  const browser = await connectBrowser();
  t.after(() => browser.close());

  async function newPage() {
    const page = await browser.newPage({locale: "ja-JP", viewport: {width: 1280, height: 850}});
    const errors = [];
    page.on("pageerror", error => errors.push(error.message));
    await page.goto(BASE);
    await page.waitForFunction(() => !!state && !busy);
    return {page, errors};
  }

  // Reach the human's turn with Major Improvement revealed (and more than one
  // placement left in the round so the play itself does not end the round),
  // then play E056 through the real UI.
  async function playE056OnMajorImprovement(page, api, view) {
    view = await advanceUntil(
      api, view,
      v => v.legal.includes("major_improvement") && remainingPlacements(v) > 1,
      v => humanIdle(v));
    const beforeOwnerFood = owner(view).supply.food;
    assert.equal(cardStock(view), 0, "E056 starts unplayed");
    await reload(page);
    await openSpace(page, "major_improvement");
    await page.locator("#buyKind").selectOption("minor");
    await page.locator("#minor").selectOption("E056");
    const played = await uiPost(page, "/api/play", () => page.locator("#confirm").click());
    assert.ok(owner(played.view).played_cards.includes("E056"),
      "E056 must be in the played area after the UI play");
    assert.equal(cardStock(played.view), 4, "on play places exactly 4 food on the card");
    assert.equal(owner(played.view).supply.food, beforeOwnerFood,
      "on-play food goes to the card, not the owner's supply");
    for (let seat = 1; seat < played.view.public.players.length; seat++) {
      assert.equal(cardStock(played.view, seat), 0, `seat ${seat} holds no E056 stock`);
    }
    return played.view;
  }

  // Snapshot before the final human placement. Other seats can still act;
  // use the actual next-round starter, since another seat may take Meeting Place.
  // The human's final action is food-neutral and the fillers cannot grant food.
  async function advanceRound(api, view) {
    let current = view;
    const round = current.public.round;
    for (let step = 0; step < 240; step++) {
      if (current.public.round > round) {
        return {exact: false, after: current};
      }
      if (current.harvest) {
        current = await finishHarvestApi(api, current);
        continue;
      }
      assert.ok(!current.decision, `unexpected decision ${current.decision?.type}`);
      if (current.public.work_quota[0] - current.public.workers_placed[0] === 1) {
        const before = {
          round,
          startPlayer: current.public.start_player,
          card: cardStock(current),
          ownerFood: owner(current).supply.food,
        };
        const space = neutralSpace(current);
        assert.ok(space, `no food-neutral space at the end of round ${round}`);
        current = await api("/api/play", {space, detail: "None"});
        if (current.harvest) current = await finishHarvestApi(api, current);
        assert.equal(current.public.round, round + 1,
          `the last placement of round ${round} must open round ${round + 1}`);
        return {exact: true, before, after: current};
      }
      const action = humanIdle(current);
      assert.ok(action, `no human idle action at round ${round}`);
      current = await api("/api/play", {space: action[0], detail: "None"});
    }
    throw new Error(`round ${round} did not advance`);
  }

  // The human acts on food-neutral spaces until the round reaches
  // `targetRound`. Used for rounds without a harvest.
  async function humanNeutralToNextRound(api, view, targetRound) {
    let current = view;
    for (let step = 0; step < 240; step++) {
      if (current.public.round >= targetRound) return current;
      if (current.harvest) {
        current = await finishHarvestApi(api, current);
        continue;
      }
      assert.ok(!current.decision, `unexpected decision ${current.decision?.type}`);
      const space = neutralSpace(current);
      assert.ok(space, `no food-neutral space at round ${current.public.round}`);
      current = await api("/api/play", {space, detail: "None"});
    }
    throw new Error(`round did not reach ${targetRound}`);
  }

  function assertExactBoundary(boundary, label) {
    assert.equal(boundary.exact, true, `${label}: expected a food-neutral final human placement`);
    const {before, after} = boundary;
    const moved = after.public.start_player === 1 && before.card > 0 ? 1 : 0;
    assert.equal(cardStock(after), before.card - moved,
      `${label}: E056 stock after round ${before.round} (start_player=${before.startPlayer})`);
    const harvest = HARVEST_ROUNDS.has(before.round);
    const feeding = harvest ? Math.min(4, before.ownerFood) : 0;
    assert.equal(owner(after).supply.food, before.ownerFood - feeding + moved,
      `${label}: owner food after round ${before.round} (harvest=${harvest})`);
    for (let seat = 1; seat < after.public.players.length; seat++) {
      assert.equal(cardStock(after, seat), 0, `${label}: seat ${seat} holds no E056 stock`);
    }
  }

  await t.test("2p last in turn order: 4 food on card, 1 moves per round 4->0, empty stays 0, save/load", async t => {
    const started = Date.now();
    const {page, errors} = await newPage();
    t.diagnostic(`timing 2p: newPage=${Date.now() - started}`);
    try {
      const api = apiFor(page);
      const deal = await dealWithCards(api, {
        players: 2,
        cardIds: ["E056"],
        accept: view => view.public.start_player === 1,
      });
      let view = await playE056OnMajorImprovement(page, api, deal.view);
      assert.equal(view.public.start_player, 1, "owner seat 0 is last in 2p");

      const expectedBefore = [4, 3, 2, 1, 0];
      for (let index = 0; index < expectedBefore.length; index++) {
        assert.equal(cardStock(view), expectedBefore[index],
          `card stock before boundary ${index + 1}`);
        const boundary = await advanceRound(api, view);
        assert.equal(boundary.before.startPlayer, 1,
          "the owner must stay last in turn order while Meeting Place is not taken");
        assertExactBoundary(boundary, `2p boundary ${index + 1}`);
        view = boundary.after;
        const expectedAfter = expectedBefore[index] === 0 ? 0 : expectedBefore[index] - 1;
        assert.equal(cardStock(view), expectedAfter,
          `E056 stock after boundary ${index + 1}`);
        assert.equal(view.public.start_player, 1, "start player must stay seat 1");

        if (index === 1) {
          // Save, reload the page, load the save, and continue from the
          // restored game: the card stock (2 food), played area, owner food
          // and round must survive, and later boundaries must keep working.
          const saved = await api("/api/save", {});
          assert.equal(typeof saved.save_text, "string");
          const snapshot = {
            round: view.public.round,
            startPlayer: view.public.start_player,
            card: cardStock(view),
            ownerFood: owner(view).supply.food,
            played: owner(view).played_cards.slice(),
          };
          assert.equal(snapshot.card, 2);
          await reload(page);
          const loaded = await loadSaveText(page, saved.save_text);
          for (const candidate of [loaded, await state(page)]) {
            assert.equal(candidate.public.round, snapshot.round, "round survives save/load");
            assert.equal(candidate.public.start_player, snapshot.startPlayer,
              "start player survives save/load");
            assert.equal(cardStock(candidate), snapshot.card, "card stock survives save/load");
            assert.equal(owner(candidate).supply.food, snapshot.ownerFood,
              "owner food survives save/load");
            assert.deepEqual(owner(candidate).played_cards, snapshot.played,
              "played E056 survives save/load");
          }
          view = loaded;
        }
      }
      assert.deepEqual(errors, []);
    } finally {
      await page.close();
    }
  });

  await t.test("not last in turn order: Meeting Place keeps the owner first and moves nothing (2/3/4p)", async t => {
    for (const players of [2, 3, 4]) {
      const pageStart = Date.now();
      const {page, errors} = await newPage();
      t.diagnostic(`timing notlast ${players}p: newPage=${Date.now() - pageStart}`);
      try {
        const api = apiFor(page);
        const deal = await dealWithCards(api, {
          players,
          cardIds: ["E056"],
          accept: view => view.public.start_player === 0,
        });
        let view = deal.view;
        assert.equal(view.public.active_player, 0, "the owner acts first in round 1");
        assert.ok(view.legal.includes("meeting_place"), "Meeting Place is available");
        const beforeOwnerFood = owner(view).supply.food;
        const meetingFood = view.public.accumulations?.meeting_place ?? 0;
        assert.equal(cardStock(view), 0, "E056 starts unplayed");

        await reload(page);
        const played = await playMinorWithUi(page, "E056", "meeting_place");
        view = played.view;
        assert.ok(owner(view).played_cards.includes("E056"),
          `${players}p: E056 must be in the played area after the UI play`);
        assert.equal(view.public.start_player, 0, `${players}p: the owner took the start-player token`);
        assert.equal(cardStock(view), 4, `${players}p: on play places exactly 4 food on the card`);
        assert.equal(owner(view).supply.food, beforeOwnerFood + meetingFood,
          `${players}p: only Meeting Place food enters the owner's supply`);
        for (let seat = 1; seat < players; seat++) {
          assert.equal(cardStock(view, seat), 0, `${players}p: seat ${seat} holds no E056 stock`);
        }

        // Round 1: the owner started the round, so the owner is not last. The
        // owner's remaining placement is food-neutral and round 1 has no
        // harvest, so no seat's food changes and the card stays at 4.
        view = await humanNeutralToNextRound(api, view, 2);
        assert.equal(view.public.start_player, 0, `${players}p: start player stays seat 0`);
        assert.equal(cardStock(view), 4, `${players}p: not last in round 1, no food moves`);
        assert.equal(owner(view).supply.food, beforeOwnerFood + meetingFood,
          `${players}p: owner food unchanged when not last`);

        // Round 2: the owner takes Meeting Place again (without playing a
        // card) and stays first, so the next boundary also moves nothing.
        assert.ok(view.legal.includes("meeting_place"), `${players}p: Meeting Place is available in round 2`);
        const secondMeetingFood = view.public.accumulations?.meeting_place ?? 0;
        view = await api("/api/play", {space: "meeting_place", detail: "None"});
        assert.equal(view.public.start_player, 0, `${players}p: owner keeps the start-player token`);
        assert.equal(cardStock(view), 4, `${players}p: card unchanged by Meeting Place`);
        view = await humanNeutralToNextRound(api, view, 3);
        assert.equal(view.public.start_player, 0, `${players}p: start player stays seat 0`);
        assert.equal(cardStock(view), 4, `${players}p: not last in round 2, no food moves`);
        assert.equal(owner(view).supply.food, beforeOwnerFood + meetingFood + secondMeetingFood,
          `${players}p: owner food unchanged when not last`);
        assert.deepEqual(errors, []);
      } finally {
        await page.close();
      }
    }
  });

  await t.test("3p and 4p: play stores 4 on the card and each boundary follows last-in-turn-order", async t => {
    for (const players of [3, 4]) {
      const pageStart = Date.now();
      const {page, errors} = await newPage();
      t.diagnostic(`timing 3p4p ${players}p: newPage=${Date.now() - pageStart}`);
      try {
        const api = apiFor(page);
        const deal = await dealWithCards(api, {
          players,
          cardIds: ["E056"],
          accept: view => view.public.start_player === 1,
        });
        let view = await playE056OnMajorImprovement(page, api, deal.view);
        assert.equal(view.public.start_player, 1,
          `${players}p: owner seat 0 is last in turn order while seat 1 starts`);
        for (let index = 0; index < 3; index++) {
          const beforeCard = cardStock(view);
          const boundary = await advanceRound(api, view);
          view = boundary.after;
          assertExactBoundary(boundary, `${players}p boundary ${index + 1}`);
          // CPU seats may take Meeting Place during the round, which changes
          // the next round's start player (and with it whether the owner is
          // last); the exact assertion above uses the snapshot token holder.
          assert.ok(cardStock(view) === beforeCard || cardStock(view) === beforeCard - 1,
            `${players}p: E056 stock changes by at most 1 per round`);
        }
        assert.deepEqual(errors, []);
      } finally {
        await page.close();
      }
    }
  });
});
