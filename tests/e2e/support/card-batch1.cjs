"use strict";

const assert = require("node:assert/strict");
const {applyView, VIEW_PATHS} = require("../optional-choice-helpers.cjs");

const BASE = process.env.AGRICOLA_WEB_URL || "http://127.0.0.1:8787/";
const WOOD_SPACES = ["forest", "copse", "grove"];
const BUILDING_SPACES = [
  "forest", "copse", "grove", "clay_pit", "hollow", "reed_bank",
  "western_quarry", "eastern_quarry",
];
const IDLE_SPACES = [
  "day_laborer", "fishing", "grain_seeds", "traveling_players",
  "meeting_place", "clay_pit", "reed_bank", "western_quarry", "eastern_quarry",
  "hollow", "copse", "grove", "forest",
];
const FEEDING_PRIORITIES = [
  "stored_food", "joinery", "pottery", "basketry", "vegetables",
  "grain", "sheep", "boar", "cattle",
];
const url = route => new URL(route, BASE).href;
const owner = view => view.public.players[0];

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
  return async function api(route, data = {}) {
    const response = await page.request.post(url(route), {data});
    const text = await response.text();
    assert.ok(response.ok(), `${route} rejected: ${text.slice(0, 500)}`);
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
  assert.ok(response.ok(), `/api/state rejected: ${text.slice(0, 500)}`);
  const view = JSON.parse(text);
  trackPage(page);
  pageState.get(page).view = view;
  return view;
}

async function reload(page) {
  trackPage(page);
  if (page.url() === "about:blank") {
    await page.goto(BASE);
    pageState.get(page).view = null;
    await page.waitForFunction(() => !!state && !busy);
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
    else {
      await page.reload();
      await page.waitForFunction(() => !!state && !busy);
    }
  } else {
    return;
  }
  markClean(page);
}

async function uiPost(page, route, action) {
  const waiting = page.waitForResponse(response =>
    new URL(response.url()).pathname === route && response.request().method() === "POST");
  await action();
  const response = await waiting;
  const text = await response.text();
  assert.ok(response.ok(), `${route} rejected: ${text.slice(0, 500)}`);
  const view = JSON.parse(text);
  await page.waitForFunction(() => !busy);
  await page.locator("#editor").waitFor({state: "hidden"}).catch(() => {});
  pageState.get(page).view = VIEW_PATHS.has(route) ? view : null;
  markClean(page);
  return {view, payload: response.request().postDataJSON()};
}

async function openSpace(page, space) {
  const opened = await page.evaluate(space => {
    const button = document.querySelector(`#actions button[data-space="${space}"]`);
    if (!button || button.disabled) return false;
    button.scrollIntoView({block: "center", inline: "center"});
    const rect = button.getBoundingClientRect();
    if (!rect.width || !rect.height) return false;
    button.click();
    return Boolean(document.querySelector("#editor")?.open);
  }, space);
  assert.ok(opened, `space ${space} is not offered in the UI`);
}

async function playMinorWithUi(page, cardId, space = "meeting_place") {
  await openSpace(page, space);
  return uiPost(page, "/api/play", () => page.evaluate(id => {
    document.querySelector("#minor").value = id;
    document.querySelector("#confirm").click();
  }, cardId));
}

async function playOccupationWithUi(page, cardId, space = "lessons") {
  await openSpace(page, space);
  return uiPost(page, "/api/play", () => page.evaluate(id => {
    document.querySelector("#occupation").value = id;
    document.querySelector("#confirm").click();
  }, cardId));
}

async function placeWithUi(page, space) {
  await openSpace(page, space);
  return uiPost(page, "/api/play", () => page.evaluate(() => document.querySelector("#confirm").click()));
}

async function fillPasture(page) {
  const chip = page.locator('#fields .chips button[data-kind="new"]').first();
  if (await chip.count()) await chip.click();
  else await page.locator("#pastures").fill("1");
  assert.notEqual(await page.locator("#pastures").inputValue(), "", "a pasture was selected");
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

function idleAction(view, avoid = []) {
  const space = IDLE_SPACES.find(id => !avoid.includes(id) && view.legal.includes(id));
  return space ? [space, "None"] : null;
}

async function advanceUntil(api, view, done, choose, maxSteps = 160) {
  for (let step = 0; step < maxSteps; step++) {
    if (done(view)) return view;
    if (view.harvest) {
      view = await finishHarvestApi(api, view);
      continue;
    }
    if (view.decision) throw new Error(`unexpected decision ${view.decision.type} during setup`);
    const action = choose ? choose(view) : idleAction(view);
    assert.ok(action, `no legal setup action at round ${view.public.round}`);
    const [space, detail] = action;
    view = await api("/api/play", {space, detail: detail ?? "None"});
  }
  throw new Error("setup did not reach the requested state within the step budget");
}

async function dealWithCards(api, {players = 2, cardIds, overrides = {}, accept = null}) {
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
    const trial = await api("/api/new", {players, seed, budget: 1, card_set: {definitions}});
    const replace = new Map();
    for (const kind of ["occupation", "minor_improvement"]) {
      const wanted = realByKind[kind];
      const slots = trial.hand.filter(id => id.startsWith(`E2E_${kind}_`)).slice(0, wanted.length);
      if (slots.length < wanted.length) break;
      slots.forEach((slot, index) => replace.set(slot, wanted[index]));
    }
    if (replace.size !== real.length) continue;
    const dealDefinitions = definitions.map(card => replace.get(card.id) ?? card);
    const dealt = await api("/api/new", {
      players, seed, budget: 1, card_set: {definitions: dealDefinitions},
    });
    if (!real.every(card => dealt.hand.includes(card.id))) continue;
    if (accept && !accept(dealt)) continue;
    return {
      players,
      seed,
      card_set: {definitions: dealDefinitions},
      view: dealt,
    };
  }
  throw new Error(`could not deal ${cardIds.join(", ")} into the human hand`);
}

function setupOccupation(id, gains = {}, extraEffects = []) {
  const effects = Object.entries(gains)
    .filter(([, amount]) => amount > 0)
    .map(([good, amount]) => ({OnPlayGain: {good, amount}}));
  return {
    id,
    kind: "occupation",
    cost: [],
    points: 0,
    effects: [...effects, ...extraEffects],
  };
}

module.exports = {
  BASE,
  BUILDING_SPACES,
  WOOD_SPACES,
  advanceUntil,
  apiFor,
  dealWithCards,
  fillPasture,
  finishHarvestApi,
  idleAction,
  openSpace,
  owner,
  placeWithUi,
  playMinorWithUi,
  playOccupationWithUi,
  reload,
  setupOccupation,
  state,
  uiPost,
};
