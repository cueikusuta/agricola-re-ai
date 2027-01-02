"use strict";

const assert = require("node:assert/strict");
const {connectBrowser} = require("./support/browser.cjs");

const origin = process.env.AGRICOLA_WEB_URL || "http://127.0.0.1:8787/";
const endpoint = route => new URL(route, origin).href;

const FEED_PRIORITIES = [
  "stored_food", "joinery", "pottery", "basketry", "vegetables",
  "grain", "sheep", "boar", "cattle",
];

// Definitions for cards that are implemented in the engine/registry but are
// not part of the 4-player "implemented" preset on this branch.
const CUSTOM_CARD_DEFINITIONS = {
  C035: {
    id: "C035", kind: "minor_improvement", cost: [["wood", 1]], points: 7,
    effects: [
      {Prerequisite: {rule: {maximum_occupations: 0}}},
      {Prerequisite: {rule: "no_hand_discard"}},
      {Passive: {rule: "prohibit_hand_discard"}},
      {EndGameBonus: {rule: "minus_per_hand_card"}},
    ],
  },
  C064: {
    id: "C064", kind: "minor_improvement", cost: [["wood", 1], ["clay", 2]], points: 1,
    effects: [
      {StartRoundPlaceFoodOnNextRoundSpaces: {grain_cost: 1, food_per_space: 1, num_spaces: 4}},
      "StartRoundCollectOwnRoundSpace",
    ],
  },
  C112: {
    id: "C112", kind: "occupation", cost: [], points: 0,
    effects: [{
      Passive: {
        rule: {
          action_timing: {
            card_id: "C112", phase: "before_worker_space",
            condition: {space_in: ["grain_utilization", "farmland", "cultivation"]},
            effect: {
              optional_exchange_good: {
                give_good: "food", give_amount: 1,
                receive_good: "grain", receive_amount: 1,
              },
            },
            optional: true,
          },
        },
      },
    }],
  },
  C117: {
    id: "C117", kind: "occupation", cost: [], points: 0,
    effects: [{Passive: {rule: "orthogonal_adjacent_wood"}}],
  },
  C132: {
    id: "C132", kind: "occupation", cost: [], points: 0,
    effects: [
      {Passive: {rule: "timber_shingle_maker"}},
      {EndGameBonus: {rule: "stone_house_rooms_with_wood"}},
    ],
  },
  C149: {
    id: "C149", kind: "occupation", cost: [], points: 0,
    effects: [{OtherPlayerInterruptCard: {kind: "c149_material_recycler"}}],
  },
  C151: {
    id: "C151", kind: "occupation", cost: [], points: 0,
    effects: [{OtherPlayerInterruptCard: {kind: "c151_sow_instructor"}}],
  },
  // C153 原型製作者 (Pattern Maker): each time another player renovates, the
  // owner may exchange exactly 2 wood for 1 grain, 1 food and 1 bonus point.
  // Same unwired tier-3 kind as C149: engine/registry only, never dealt into
  // an ordinary pool, so the Web verification seats it explicitly.
  C153: {
    id: "C153", kind: "occupation", cost: [], points: 0,
    effects: [{OtherPlayerInterruptCard: {kind: "c153_pattern_maker"}}],
  },
  D009: {
    id: "D009", kind: "minor_improvement", cost: [], points: 0,
    effects: [
      {Prerequisite: {rule: {minimum_animals: {animal: "sheep", number: 2}}}},
      {
        OnPlayExchange: {
          give: [{animal: "sheep"}, {animal: "sheep"}],
          receive: [{animal: "boar"}, {animal: "cattle"}],
          give_is_cost: false, optional: false, cap: null,
        },
      },
    ],
    post_play: "left_neighbor_hand",
  },
  D160: {
    id: "D160", kind: "occupation", cost: [], points: 0,
    effects: [{OtherPlayerReactionCard: {kind: "d160_midwife"}}],
  },
};

const baseDefinitionsByPlayers = new Map();

function launchBrowser(t) {
  const chrome = process.env.AGRICOLA_CHROME_BIN;
  return connectBrowser({
    ...(chrome ? {executablePath: chrome} : {channel: "chrome"}),
    headless: true,
  });
}

async function openPage(t, viewport) {
  const browser = await launchBrowser(t);
  t.after(() => browser.close());
  const page = await browser.newPage({
    locale: "ja-JP",
    viewport: viewport || {width: 1280, height: 850},
  });
  page.setDefaultTimeout(15000);
  const errors = [];
  page.on("pageerror", error => errors.push(error.message));
  const send = async (route, data) => {
    const response = await page.request.post(endpoint(route), {data});
    const text = await response.text();
    assert.ok(response.ok(), `${route}: ${text}`);
    return JSON.parse(text);
  };
  await page.goto(origin);
  await page.waitForFunction(() => typeof state !== "undefined" && state !== null && !busy);
  return {browser, page, errors, send};
}

async function standardDefinitions(send, players) {
  if (!baseDefinitionsByPlayers.has(players)) {
    const view = await send("/api/new", {players, seed: 42, budget: 1, preset: "implemented"});
    const defs = new Map(view.card_definitions.map(card => [card.id, card]));
    baseDefinitionsByPlayers.set(players, defs);
  }
  return baseDefinitionsByPlayers.get(players);
}

async function cardSetFor(send, players, ids) {
  const base = await standardDefinitions(send, players);
  const targets = ids.map(id => {
    const def = base.get(id) || CUSTOM_CARD_DEFINITIONS[id];
    assert.ok(def, `missing card definition for ${id}`);
    return def;
  });
  const occupations = targets.filter(card => card.kind === "occupation").length;
  const minors = targets.filter(card => card.kind === "minor_improvement").length;
  const fillers = [];
  for (let i = occupations; i < 7 * players; i++) {
    fillers.push({id: `B3_FILL_O_${players}_${i}`, kind: "occupation", cost: [], points: 0, effects: []});
  }
  for (let i = minors; i < 7 * players; i++) {
    fillers.push({id: `B3_FILL_M_${players}_${i}`, kind: "minor_improvement", cost: [], points: 0, effects: []});
  }
  return {definitions: [...targets, ...fillers]};
}

async function findSeed(send, players, ids, predicate, {extra = false, maxSeed = 60} = {}) {
  const cardSet = await cardSetFor(send, players, ids);
  for (let seed = 1; seed <= maxSeed; seed++) {
    const view = await send("/api/new", {players, seed, budget: 1, extra, card_set: cardSet});
    if (predicate(view)) return {seed, view, cardSet};
  }
  throw new Error(`no seed found for ${ids.join(",")}`);
}

async function startGame(send, players, cardSet, seed, extra = false) {
  return send("/api/new", {players, seed, budget: 1, extra, card_set: cardSet});
}

async function resolveHarvest(send, view) {
  for (let guard = 0; guard < 12 && view.harvest; guard++) {
    if (view.harvest.phase === "feeding") {
      view = await send("/api/harvest", {
        feeding: {priorities: FEED_PRIORITIES, preserve_pairs_first: true},
      });
    } else if (view.harvest.phase === "breeding") {
      view = await send("/api/harvest", {breeding: {births: [], before_birth: null}});
    } else {
      throw new Error(`unexpected harvest phase: ${view.harvest.phase}`);
    }
  }
  assert.equal(view.harvest ?? null, null, "harvest must resolve to completion");
  return view;
}

async function play(send, space, detail = "None") {
  return send("/api/play", {space, detail});
}

async function syncPage(page) {
  await page.reload();
  await page.waitForFunction(() => typeof state !== "undefined" && state !== null && !busy);
}

async function visibleActionButton(page, space) {
  const button = page.locator(`#actions button[data-space="${space}"]`);
  const next = page.locator("#actionNav").getByRole("button", {name: "次へ", exact: true});
  for (let i = 0; i < 12; i++) {
    if (await button.count() && await button.isVisible()) return button;
    if (!(await next.count()) || !(await next.isVisible())) break;
    await next.click();
  }
  await button.waitFor({state: "visible"});
  return button;
}

async function uiPlay(page, space, prepare) {
  const button = await visibleActionButton(page, space);
  await button.click();
  await page.locator("#editor").waitFor({state: "visible"});
  if (prepare) await prepare(page);
  const waiting = page.waitForResponse(response =>
    new URL(response.url()).pathname === "/api/play" && response.request().method() === "POST");
  await page.locator("#confirm").click();
  const response = await waiting;
  const text = await response.text();
  assert.ok(response.ok(), text);
  const payload = response.request().postDataJSON();
  const view = JSON.parse(text);
  await page.waitForFunction(() => !busy);
  return {view, payload};
}

async function uiDecision(page, click) {
  const waiting = page.waitForResponse(response =>
    new URL(response.url()).pathname === "/api/decision" && response.request().method() === "POST");
  await click();
  const response = await waiting;
  const text = await response.text();
  assert.ok(response.ok(), text);
  const payload = response.request().postDataJSON();
  const view = JSON.parse(text);
  await page.waitForFunction(() => !busy);
  return {view, payload};
}

function player(view, seat = 0) {
  return view.public.players[seat];
}

function roomsOf(playerState) {
  return playerState.farm.filter(cell => cell.tile === "Room").length;
}

module.exports = {
  origin,
  endpoint,
  CUSTOM_CARD_DEFINITIONS,
  FEED_PRIORITIES,
  openPage,
  standardDefinitions,
  cardSetFor,
  findSeed,
  startGame,
  resolveHarvest,
  play,
  syncPage,
  visibleActionButton,
  uiPlay,
  uiDecision,
  player,
  roomsOf,
};
