"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const h = require("./card-batch3-helpers.cjs");

const IDLE_SPACES = [
  "day_laborer", "fishing", "grain_seeds", "clay_pit", "reed_bank",
  "resource_market", "western_quarry", "eastern_quarry",
  "traveling_players", "hollow", "copse", "grove", "forest",
];

async function startC035Game(t, send) {
  const found = await h.findSeed(send, 2, ["C035"], view => view.hand.includes("C035"));
  await h.startGame(send, 2, found.cardSet, found.seed);
  return found;
}

function idleSpace(view) {
  return IDLE_SPACES.find(space => view.legal.includes(space));
}

// C035 is held out of the shared deal pool pending the separate pool-admission
// step, so this controlled deal uses the real registered definition shape with
// all printed rules: no occupations, no prior hand discard, no hand discard
// while in play, and -1 point per remaining hand card at end scoring.
test("C035: penalizes hand at end scoring and survives save/reload/replay", {
  timeout: 300000,
}, async t => {
  const {page, errors, send} = await h.openPage(t);
  const found = await startC035Game(t, send);
  await h.syncPage(page);

  const definition = found.view.card_definitions.find(card => card.id === "C035");
  assert.ok(definition, "C035 definition is supplied to the controlled game");
  assert.equal(definition.kind, "minor_improvement");
  assert.deepEqual(definition.cost, [["wood", 1]]);
  assert.equal(definition.points, 7);

  const wood = await h.uiPlay(page, "forest");
  assert.equal(h.player(wood.view).supply.wood, 3);
  await h.syncPage(page);

  const played = await h.uiPlay(page, "meeting_place", async p => {
    await p.locator("#minor").selectOption("C035");
  });
  assert.deepEqual(played.payload.detail, {PlayMinor: {card_id: "C035"}});
  const owner = h.player(played.view);
  assert.equal(owner.supply.wood, 2, "1 wood printed cost");
  assert.ok(owner.played_cards.includes("C035"));
  assert.equal(played.view.hand.includes("C035"), false);
  assert.equal(played.view.hand.length, 13);
  assert.match(await page.locator("#cardBrowser").textContent(), /C035/);

  const midScore = played.view.standings.scores.find(score => score.player_id === 0);
  assert.equal(midScore.categories.cards, 7, "C035 printed 7 victory points");
  assert.equal(midScore.categories.card_bonus, -played.view.hand.length,
    "C035 deducts 1 point per remaining hand card");

  // Save -> reload -> resave keeps the same public state, standings and log.
  const saved = await send("/api/save", {});
  const original = JSON.parse(saved.save_text);
  assert.ok(original.game.log.integrity_hash);
  const loadedResponse = await page.request.post(h.endpoint("/api/load"), {
    headers: {"content-type": "application/json"},
    data: saved.save_text,
  });
  const loadedText = await loadedResponse.text();
  assert.ok(loadedResponse.ok(), loadedText);
  const loaded = JSON.parse(loadedText);
  assert.deepEqual(loaded.public, played.view.public);
  assert.deepEqual(loaded.standings, played.view.standings);
  await h.syncPage(page);
  assert.deepEqual(await page.evaluate(() => state.public), loaded.public);
  const resaved = JSON.parse((await send("/api/save", {})).save_text);
  assert.equal(resaved.game.log.integrity_hash, original.game.log.integrity_hash);
  assert.deepEqual(resaved.game.public, original.game.public);

  // Drive the game to its real end; no additional card is played.
  let view = loaded;
  for (let guard = 0; guard < 500 && !view.public.finished; guard++) {
    if (view.harvest) {
      view = await h.resolveHarvest(send, view);
      continue;
    }
    assert.equal(view.decision, null, `unexpected decision ${view.decision?.type}`);
    const space = idleSpace(view);
    assert.ok(space, `no idle action at round ${view.public.round}`);
    view = await h.play(send, space, "None");
  }
  assert.equal(view.public.finished, true, "the game reaches its natural end");
  assert.equal(view.hand.includes("C035"), false);
  const finalScore = view.standings.scores.find(score => score.player_id === 0);
  assert.equal(finalScore.categories.cards, 7, "C035 printed points remain at end scoring");
  assert.equal(finalScore.categories.card_bonus, -view.hand.length,
    "end scoring deducts 1 point per card left in C035 owner's hand");
  assert.equal(finalScore.categories.card_bonus, -13);

  // The finished game also survives save -> reload -> replay identically.
  const finalSaved = await send("/api/save", {});
  const finalOriginal = JSON.parse(finalSaved.save_text);
  const finalLoadedResponse = await page.request.post(h.endpoint("/api/load"), {
    headers: {"content-type": "application/json"},
    data: finalSaved.save_text,
  });
  const finalLoadedText = await finalLoadedResponse.text();
  assert.ok(finalLoadedResponse.ok(), finalLoadedText);
  const finalLoaded = JSON.parse(finalLoadedText);
  assert.equal(finalLoaded.public.finished, true);
  assert.deepEqual(finalLoaded.standings, view.standings);
  const finalResaved = JSON.parse((await send("/api/save", {})).save_text);
  assert.equal(finalResaved.game.log.integrity_hash, finalOriginal.game.log.integrity_hash);
  assert.deepEqual(finalResaved.game.public, finalOriginal.game.public);
  assert.deepEqual(errors, []);
});

test("C035: rejects play after an occupation was played", {
  timeout: 150000,
}, async t => {
  const {page, errors, send} = await h.openPage(t);
  const found = await startC035Game(t, send);
  const definitions = new Map(found.view.card_definitions.map(card => [card.id, card]));
  const occupationId = found.view.hand.find(id => definitions.get(id)?.kind === "occupation");
  assert.ok(occupationId, "the starting hand also contains an occupation");
  await h.syncPage(page);

  const wood = await h.uiPlay(page, "forest");
  assert.equal(h.player(wood.view).supply.wood, 3);
  await h.syncPage(page);

  const played = await h.uiPlay(page, "lessons", async p => {
    await p.locator("#occupation").selectOption(occupationId);
  });
  assert.ok(played.view.public.players[0].played_cards.includes(occupationId));

  // Advance to the next opportunity to use Meeting Place while keeping wood.
  let view = played.view;
  for (let guard = 0; guard < 80; guard++) {
    if (view.harvest) {
      view = await h.resolveHarvest(send, view);
      continue;
    }
    assert.equal(view.decision, null, `unexpected decision ${view.decision?.type}`);
    if (view.legal.includes("meeting_place")) break;
    const space = idleSpace(view);
    assert.ok(space, `no idle action at round ${view.public.round}`);
    view = await h.play(send, space, "None");
  }
  assert.ok(view.legal.includes("meeting_place"), "Meeting Place is available");
  assert.ok(h.player(view).supply.wood >= 1, "wood is available for the attempt");

  const refused = await page.request.post(h.endpoint("/api/play"), {
    data: {space: "meeting_place", detail: {PlayMinor: {card_id: "C035"}}},
  });
  const refusedText = await refused.text();
  assert.equal(refused.ok(), false, "C035 must be refused after an occupation is played");
  assert.match(refusedText, /prerequisites are unmet/);
  assert.ok(h.player(view).played_cards.includes(occupationId));
  assert.equal(view.hand.includes("C035"), true);

  await h.syncPage(page);
  assert.deepEqual(await page.evaluate(() => state.public.players[0].played_cards), h.player(view).played_cards);
  assert.deepEqual(errors, []);
});
