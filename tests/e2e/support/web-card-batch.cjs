"use strict";

const assert = require("node:assert/strict");
const {applyView, VIEW_PATHS} = require("../optional-choice-helpers.cjs");

const BASE = process.env.AGRICOLA_WEB_URL || "http://127.0.0.1:8787/";
const WOOD_SPACES = ["forest", "copse", "grove"];
const IDLE_SPACES = [
  "day_laborer", "fishing", "grain_seeds", "clay_pit", "reed_bank",
  "resource_market", "western_quarry", "eastern_quarry",
  "traveling_players", "hollow", "copse", "grove", "forest",
];
const FEEDING_PRIORITIES = [
  "stored_food", "joinery", "pottery", "basketry", "vegetables",
  "grain", "sheep", "boar", "cattle",
];

const owner = view => view.public.players[0];
const __prof = {apiByPath: {}, apiMs: 0, uiPost: 0, uiPostMs: 0, openSpace: 0, openSpaceMs: 0, reload: 0, reloadMs: 0, applyViews: 0, pageReloads: 0, stateFetches: 0};
process.on("exit", () => {
  console.log(`[PROF wcb] ${JSON.stringify(__prof)}`);
});
const url = route => new URL(route, BASE).href;

const pageState = new WeakMap();
// The implemented pool for a player count is identical all run; reuse its
// definitions instead of asking the server for them in every test.
const implementedPools = new Map();

function trackPage(page) {
  if (pageState.has(page)) return;
  pageState.set(page, {dirty: true, view: null});
  const post = page.request.post.bind(page.request);
  page.request.post = (...args) => {
    if (!String(args[0]).endsWith("/api/save")) {
      pageState.get(page).dirty = true;
      pageState.get(page).view = null;
    }
    return post(...args);
  };
}

function markClean(page) {
  trackPage(page);
  pageState.get(page).dirty = false;
}

function apiFor(page) {
  trackPage(page);
  return async function api(route, data) {
    const t0 = performance.now();
    const response = await page.request.post(url(route), {data});
    const text = await response.text();
    const t1 = performance.now();
    __prof.apiMs += t1 - t0;
    const bucket = __prof.apiByPath[route] || (__prof.apiByPath[route] = {n: 0, ms: 0});
    bucket.n += 1; bucket.ms += Math.round(t1 - t0);
    assert.equal(response.ok(), true, `${route}: ${text.slice(0, 400)}`);
    const view = JSON.parse(text);
    if (route !== "/api/save") {
      pageState.get(page).dirty = true;
      pageState.get(page).view = VIEW_PATHS.has(route) ? view : null;
    }
    return view;
  };
}

async function state(page) {
  const response = await page.request.get(url("/api/state"));
  const text = await response.text();
  assert.equal(response.ok(), true, `/api/state: ${text.slice(0, 400)}`);
  const view = JSON.parse(text);
  trackPage(page);
  pageState.get(page).view = view;
  return view;
}

async function reload(page) {
  const t0 = performance.now();
  trackPage(page);
  if (page.url() === "about:blank") {
    await page.goto(BASE);
    pageState.get(page).view = null;
  } else if (pageState.get(page).dirty) {
    let view = pageState.get(page).view;
    if (!view) {
      const response = await page.request.get(url("/api/state"));
      if (response.ok()) {
        view = await response.json();
        pageState.get(page).view = view;
      }
    }
    if (view) await applyView(page, view);
    else await page.reload();
  } else {
    return;
  }
  await page.waitForFunction(() => state !== null && !busy);
  markClean(page);
  __prof.reload += 1;
  __prof.reloadMs += performance.now() - t0;
}

async function uiPost(page, route, action) {
  const [response] = await Promise.all([
    page.waitForResponse(r =>
      new URL(r.url()).pathname === route && r.request().method() === "POST"),
    action(),
  ]);
  const text = await response.text();
  assert.equal(response.ok(), true, `${route}: ${text.slice(0, 400)}`);
  await page.waitForFunction(() => !busy);
  const view = JSON.parse(text);
  pageState.get(page).view = VIEW_PATHS.has(route) ? view : null;
  markClean(page);
  return view;
}

async function openSpace(page, space) {
  const t0 = performance.now();
  try {
  const point = await page.evaluate(space => {
    const button = document.querySelector(`#actions button[data-space="${space}"]`);
    if (!button || button.disabled) return null;
    button.scrollIntoView({block: "center", inline: "center"});
    const rect = button.getBoundingClientRect();
    if (!rect.width || !rect.height) return null;
    return {x: rect.left + rect.width / 2, y: rect.top + rect.height / 2};
  }, space);
  assert.ok(point, `${space} should be visible in the action list`);
  await page.mouse.click(point.x, point.y);
  } finally {
    __prof.openSpace += 1;
    __prof.openSpaceMs += performance.now() - t0;
  }
}

async function playMinorWithUi(page, cardId) {
  await openSpace(page, "meeting_place");
  await page.locator("#minor").selectOption(cardId);
  return uiPost(page, "/api/play", () => page.locator("#confirm").click());
}

async function playOccupationWithUi(page, cardId, space = "lessons") {
  await openSpace(page, space);
  await page.locator("#occupation").selectOption(cardId);
  return uiPost(page, "/api/play", () => page.locator("#confirm").click());
}

async function placeWorkerWithUi(page, space) {
  await openSpace(page, space);
  return uiPost(page, "/api/play", () => page.locator("#confirm").click());
}

async function buildFenceWithUi(page, layout) {
  await openSpace(page, "fencing");
  await page.locator("#pastures").fill(layout);
  return uiPost(page, "/api/play", () => page.locator("#confirm").click());
}

async function finishHarvestApi(api, view) {
  let guard = 0;
  while (view.harvest) {
    assert.ok(guard++ < 12, "harvest should finish within its phases");
    if (view.harvest.phase === "feeding") {
      view = await api("/api/harvest", {
        feeding: {
          priorities: FEEDING_PRIORITIES,
          preserve_pairs_first: true,
          extra_crafting: [],
        },
      });
    } else if (view.harvest.phase === "breeding") {
      view = await api("/api/harvest", {breeding: {births: []}});
    } else {
      throw new Error(`unexpected harvest phase ${view.harvest.phase}`);
    }
  }
  return view;
}

async function drive(api, view, done, choose, maxSteps = 80) {
  for (let step = 0; step < maxSteps; step++) {
    if (view.harvest) {
      view = await finishHarvestApi(api, view);
      continue;
    }
    if (view.decision) {
      throw new Error(`unexpected decision ${view.decision.type} during setup`);
    }
    if (done(view)) return view;
    if (view.public.finished) throw new Error("game finished before reaching the setup state");
    const action = choose(view);
    assert.ok(action, `no legal setup action at round ${view.public.round}`);
    const [space, detail] = action;
    view = await api("/api/play", {space, detail: detail ?? "None"});
  }
  if (view.harvest) view = await finishHarvestApi(api, view);
  if (done(view)) return view;
  throw new Error("setup did not reach the requested state within the step budget");
}

function idleAction(view, avoid = []) {
  const space = IDLE_SPACES.find(id => !avoid.includes(id) && view.legal.includes(id));
  return space ? [space, "None"] : null;
}

function woodAction(view) {
  const space = WOOD_SPACES.find(id => view.legal.includes(id));
  return space ? [space, "None"] : null;
}

async function dealWithCards(api, {players = 2, cardIds, definitions: overrides = {}}) {
  let baseline = implementedPools.get(players);
  if (!baseline) {
    baseline = await api("/api/new", {players, seed: 1, budget: 1, preset: "implemented"});
    implementedPools.set(players, baseline);
  }
  const real = cardIds.map(id => {
    const definition = baseline.card_definitions.find(card => card.id === id) ?? overrides[id];
    assert.ok(definition, `${id} must come from the real card registry or be supplied`);
    return definition;
  });
  const fillers = kind => Array.from({length: players * 7}, (_, index) => ({
    id: `E2E_${kind}_${index}`,
    kind,
    cost: [],
    points: 0,
    effects: [{Prerequisite: {rule: {minimum_round: 14}}}],
  }));
  const definitions = [...fillers("occupation"), ...fillers("minor_improvement")];
  const realByKind = {
    occupation: real.filter(card => card.kind === "occupation"),
    minor_improvement: real.filter(card => card.kind === "minor_improvement"),
  };
  for (let seed = 1; seed <= 96; seed++) {
    const trial = await api("/api/new", {
      players, seed, budget: 1, card_set: {definitions},
    });
    const replace = new Map();
    for (const kind of ["occupation", "minor_improvement"]) {
      const wanted = realByKind[kind];
      const slots = trial.hand
        .filter(id => id.startsWith(`E2E_${kind}_`))
        .slice(0, wanted.length);
      if (slots.length < wanted.length) break;
      slots.forEach((slot, index) => replace.set(slot, wanted[index]));
    }
    if (replace.size !== real.length) continue;
    const dealDefinitions = definitions.map(card => replace.get(card.id) ?? card);
    const dealt = await api("/api/new", {
      players, seed, budget: 1, card_set: {definitions: dealDefinitions},
    });
    if (!real.every(card => dealt.hand.includes(card.id))) continue;
    return {
      players,
      seed,
      card_set: {definitions: dealDefinitions},
      view: dealt,
    };
  }
  throw new Error(`could not deal ${cardIds.join(", ")} into the human hand`);
}

module.exports = {
  BASE,
  apiFor,
  buildFenceWithUi,
  dealWithCards,
  drive,
  finishHarvestApi,
  idleAction,
  owner,
  placeWorkerWithUi,
  playMinorWithUi,
  playOccupationWithUi,
  reload,
  state,
  uiPost,
  woodAction,
};
