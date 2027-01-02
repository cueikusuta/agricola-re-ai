"use strict";

const assert = require("node:assert/strict");
const {after} = require("node:test");
const {chromium} = require("playwright-core");

const base = process.env.AGRICOLA_WEB_URL || "http://127.0.0.1:8787/";
const chrome = process.env.AGRICOLA_CHROME_BIN;
const sharedBrowserWs = process.env.AGRICOLA_BROWSER_WS;

const feed = {
  priorities: ["stored_food", "joinery", "pottery", "basketry", "vegetables", "grain", "sheep", "boar", "cattle"],
  preserve_pairs_first: false,
};

// Tests run sequentially in one process, so the browser connection, context
// and page are opened once per process instead of once per test file/test.
let sharedSession = null;
let sharedPage = null;

async function getSharedSession() {
  if (!sharedSession) {
    sharedSession = (async () => {
      const browser = sharedBrowserWs
        ? await chromium.connect(sharedBrowserWs)
        : await chromium.launch({
          ...(chrome ? {executablePath: chrome} : {channel: "chrome"}), headless: true,
        });
      const context = await browser.newContext({locale: "ja-JP", viewport: {width: 1280, height: 850}});
      return {browser, context};
    })();
    sharedSession.catch(() => { sharedSession = null; });
  }
  return sharedSession;
}

after(async () => {
  sharedPage = null;
  if (!sharedSession) return;
  const pending = sharedSession;
  sharedSession = null;
  try {
    const {browser, context} = await pending;
    await context.close().catch(() => {});
    await browser.close().catch(() => {});
  } catch {
    // Session setup failed earlier; nothing to close.
  }
});

async function openBrowser(t, {deferLoad = false} = {}) {
  const {browser, context} = await getSharedSession();
  if (!sharedPage || sharedPage.isClosed()) sharedPage = await context.newPage();
  const page = sharedPage;
  page.setDefaultTimeout(12000);
  const errors = [];
  const onPageError = error => errors.push(error.message);
  page.on("pageerror", onPageError);
  t.after(() => page.off("pageerror", onPageError));
  if (!deferLoad) {
    await page.goto(base);
    await page.waitForFunction(() => !!state && !busy);
  }
  return {browser, page, errors};
}

// Every endpoint that returns the authoritative game view. Other responses
// (a save payload, an error) never carry a view the UI could render.
const VIEW_PATHS = new Set([
  "/api/new", "/api/play", "/api/free", "/api/harvest", "/api/decision",
  "/api/load", "/api/action_details/commit",
]);

// The server's authoritative view for the current state, without re-fetching
// and re-running the page bundle like a full page reload would.
async function fetchView(page) {
  const response = await page.request.get(new URL("/api/state", base).href);
  if (!response.ok()) return null;
  return response.json();
}

// Replace a full page reload with the app's own state application + render,
// using the view the server just returned for this exact state. The page
// script is not re-fetched or re-executed; the editor and selection state are
// reset like a fresh load. The state and busy flag are set synchronously
// inside the same evaluate, so callers observe the rendered UI without a
// separate readiness wait.
async function applyView(page, view) {
  await page.evaluate(next => {
    const editor = document.querySelector("#editor");
    if (editor && editor.open) editor.close();
    state = next;
    busy = false;
    selectedSpace = null;
    mode = null;
    actionPage = 0;
    render();
  }, view);
}

function client(page) {
  let dirty = true;
  let lastView = null;
  const postRequest = page.request.post.bind(page.request);
  page.request.post = (...args) => {
    if (!String(args[0]).endsWith("/api/save")) {
      dirty = true;
      lastView = null;
    }
    return postRequest(...args);
  };
  async function api(path, data) {
    const response = await page.request.post(new URL(path, base).href, {data});
    const text = await response.text();
    assert.equal(response.ok(), true, `${path}: ${text}`);
    const view = JSON.parse(text);
    if (path !== "/api/save") {
      dirty = true;
      lastView = VIEW_PATHS.has(path) ? view : null;
    }
    return view;
  }
  async function uiPost(path, act) {
    const [response] = await Promise.all([
      page.waitForResponse(r => new URL(r.url()).pathname === path && r.request().method() === "POST"),
      act(),
    ]);
    const text = await response.text();
    const view = response.ok() ? JSON.parse(text) : null;
    if (response.ok()) {
      await page.waitForFunction(() => typeof busy === "undefined" || !busy).catch(() => {});
      dirty = false;
      lastView = VIEW_PATHS.has(path) ? view : null;
    } else {
      lastView = null;
    }
    return {ok: response.ok(), status: response.status(), text, view};
  }
  async function openSpace(space) {
    const opened = await page.evaluate(space => {
      const button = document.querySelector(`#actions button[data-space="${space}"]`);
      if (!button || button.disabled) return false;
      button.scrollIntoView({block: "center", inline: "center"});
      const rect = button.getBoundingClientRect();
      if (!rect.width || !rect.height) return false;
      button.click();
      return true;
    }, space);
    assert.ok(opened, `${space} should be offered`);
  }
  async function reload() {
    if (page.url() === "about:blank") {
      await page.goto(base);
      lastView = null;
      await page.waitForFunction(() => !!state && !busy);
    } else if (dirty) {
      if (!lastView) lastView = await fetchView(page);
      if (lastView) await applyView(page, lastView);
      else {
        await page.reload();
        await page.waitForFunction(() => !!state && !busy);
      }
    } else {
      return;
    }
    dirty = false;
  }
  return {api, uiPost, openSpace, reload};
}

function filler(kind, index) {
  return {
    id: `FILL_${kind}_${index}`, kind, cost: [], points: 0,
    effects: [{Prerequisite: {rule: {minimum_round: 14}}}],
  };
}

function makeSet(extras, players) {
  const definitions = [...extras];
  for (const kind of ["occupation", "minor_improvement"]) {
    for (let i = 0; i < players * 8; i++) definitions.push(filler(kind, i));
  }
  return {definitions};
}

// The implemented pool for a player count never changes during a run, so each
// worker process fetches it once instead of once per test.
const definitionMaps = new Map();

async function definitionMap(page, players = 4) {
  const key = String(players);
  if (definitionMaps.has(key)) return definitionMaps.get(key);
  const response = await page.request.post(new URL("/api/new", base).href, {
    data: {players, seed: 1, budget: 1, preset: "implemented"},
  });
  const text = await response.text();
  assert.equal(response.ok(), true, text);
  const defs = JSON.parse(text).card_definitions;
  const map = Object.fromEntries(defs.map(card => [card.id, card]));
  definitionMaps.set(key, map);
  return map;
}

async function findSeed(api, players, cardSet, wanted) {
  for (let seed = 1; seed <= 160; seed++) {
    const view = await api("/api/new", {players, seed, budget: 1, card_set: cardSet});
    if (wanted.every(id => view.hand.includes(id))) return {seed, view};
  }
  throw new Error(`no seed deals ${wanted.join(", ")} to the human hand`);
}

async function finishHarvest(api, view) {
  let current = view;
  while (current.harvest) {
    current = current.harvest.phase === "feeding"
      ? await api("/api/harvest", {feeding: feed})
      : await api("/api/harvest", {breeding: {births: []}});
  }
  return current;
}

module.exports = {
  base, feed, openBrowser, client, applyView, VIEW_PATHS,
  filler, makeSet, definitionMap, findSeed, finishHarvest,
};
