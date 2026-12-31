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

const profile = {api: 0, apiMs: 0, reload: 0, reloadMs: 0, uiPost: 0, uiPostMs: 0,
  openSpace: 0, openSpaceMs: 0, seedCalls: 0, seedMs: 0, defMap: 0, defMapMs: 0};
process.on("exit", () => {
  process.stderr.write(`PROFILE ${JSON.stringify(profile)}\n`);
});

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

function client(page) {
  let dirty = true;
  const postRequest = page.request.post.bind(page.request);
  page.request.post = (...args) => {
    dirty = true;
    return postRequest(...args);
  };
  async function api(path, data) {
    const __t = Date.now();
    const response = await page.request.post(new URL(path, base).href, {data});
    profile.api++; profile.apiMs += Date.now() - __t;
    const text = await response.text();
    assert.equal(response.ok(), true, `${path}: ${text}`);
    dirty = true;
    return JSON.parse(text);
  }
  async function uiPost(path, act) {
    const __t = Date.now();
    const [response] = await Promise.all([
      page.waitForResponse(r => new URL(r.url()).pathname === path && r.request().method() === "POST"),
      act(),
    ]);
    profile.uiPost++; profile.uiPostMs += Date.now() - __t;
    const text = await response.text();
    if (response.ok()) {
      await page.waitForFunction(() => typeof busy === "undefined" || !busy).catch(() => {});
      dirty = false;
    }
    return {ok: response.ok(), status: response.status(), text, view: response.ok() ? JSON.parse(text) : null};
  }
  async function openSpace(space) {
    const __t = Date.now();
    const tile = page.locator(`#actions button[data-space="${space}"]`);
    for (let i = 0; i < 15 && !await tile.isVisible(); i++) {
      const next = page.locator("#actionNav").getByRole("button", {name: "次へ", exact: true});
      assert.equal(await next.isEnabled(), true, `${space} should be reachable in the action pager`);
      await next.click();
    }
    assert.equal(await tile.isVisible(), true, `${space} should be offered`);
    await tile.click();
    profile.openSpace++; profile.openSpaceMs += Date.now() - __t;
  }
  async function reload() {
    const __t = Date.now();
    if (page.url() === "about:blank") {
      await page.goto(base);
    } else if (dirty) {
      await page.reload();
    } else {
      return;
    }
    await page.waitForFunction(() => !!state && !busy);
    dirty = false;
    profile.reload++; profile.reloadMs += Date.now() - __t;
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

async function definitionMap(page, players = 4) {
  const __t = Date.now();
  const response = await page.request.post(new URL("/api/new", base).href, {
    data: {players, seed: 1, budget: 1, preset: "implemented"},
  });
  const text = await response.text();
  assert.equal(response.ok(), true, text);
  const defs = JSON.parse(text).card_definitions;
  profile.defMap++; profile.defMapMs += Date.now() - __t;
  return Object.fromEntries(defs.map(card => [card.id, card]));
}

async function findSeed(api, players, cardSet, wanted) {
  const __t = Date.now();
  for (let seed = 1; seed <= 160; seed++) {
    const view = await api("/api/new", {players, seed, budget: 1, card_set: cardSet});
    profile.seedCalls++;
    if (wanted.every(id => view.hand.includes(id))) { profile.seedMs += Date.now() - __t; return {seed, view}; }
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
  base, feed, openBrowser, client, filler, makeSet, definitionMap, findSeed, finishHarvest,
};
