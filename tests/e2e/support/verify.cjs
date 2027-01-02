"use strict";

const assert = require("node:assert/strict");
const {openBrowser, client, definitionMap, makeSet, findSeed, finishHarvest} = require("../optional-choice-helpers.cjs");

const IDLE_SPACES = [
  "day_laborer", "fishing", "grain_seeds", "clay_pit", "reed_bank",
  "resource_market", "western_quarry", "eastern_quarry", "traveling_players",
  "hollow", "copse", "grove", "forest",
];

function setupOccupation(id, gains = {}, extraEffects = []) {
  const effects = Object.entries(gains)
    .filter(([, amount]) => amount > 0)
    .map(([good, amount]) => ({OnPlayGain: {good, amount}}));
  return {id, kind: "occupation", cost: [], points: 0, effects: [...effects, ...extraEffects]};
}

function idleAction(view) {
  const space = IDLE_SPACES.find(id => view.legal.includes(id));
  return space ? [space, "None"] : null;
}

async function advanceUntil(api, view, done, maxSteps = 160) {
  let current = view;
  for (let step = 0; step < maxSteps; step++) {
    if (current.harvest) {
      current = await finishHarvest(api, current);
      continue;
    }
    if (current.decision) throw new Error(`unexpected decision ${current.decision.type} during setup`);
    if (done(current)) return current;
    if (current.public.finished) throw new Error("game finished before reaching the requested state");
    const action = idleAction(current);
    assert.ok(action, `no legal idle action at round ${current.public.round}`);
    current = await api("/api/play", {space: action[0], detail: "None"});
  }
  throw new Error("setup did not reach the requested state within the step budget");
}

async function playOccupation(api, page, clientUi, cardId) {
  await clientUi.reload();
  await clientUi.openSpace("lessons");
  const played = await clientUi.uiPost("/api/play", () => page.evaluate(id => {
    document.querySelector("#occupation").value = id;
    document.querySelector("#confirm").click();
  }, cardId));
  assert.equal(played.ok, true, played.text);
  return played.view;
}

async function playMinor(api, page, clientUi, cardId, space = "meeting_place") {
  await clientUi.reload();
  await clientUi.openSpace(space);
  const played = await clientUi.uiPost("/api/play", () => page.evaluate(id => {
    document.querySelector("#minor").value = id;
    document.querySelector("#confirm").click();
  }, cardId));
  assert.equal(played.ok, true, played.text);
  return played.view;
}

const isField = cell => cell.tile === "Field" || (cell.tile && typeof cell.tile === "object" && Object.prototype.hasOwnProperty.call(cell.tile, "Field"));
const fieldCount = player => player.farm.filter(isField).length;

async function prepare(t, setupCards, wanted, players = 2) {
  const {page, errors} = await openBrowser(t, {deferLoad: true});
  const clientUi = client(page);
  const {api} = clientUi;
  const defs = await definitionMap(page, players);
  const extras = setupCards.map(card => typeof card === "string" ? defs[card] : card);
  const cardSet = makeSet(extras, players);
  const {seed, view} = await findSeed(api, players, cardSet, wanted);
  assert.ok(view);
  return {page, errors, api, ...clientUi, seed, cardSet, view};
}

async function saveReload(page) {
  const saved = await page.request.post(new URL("/api/save", page.url()).href, {data: {}});
  assert.equal(saved.ok(), true, await saved.text());
  const {save_text} = await saved.json();
  const waiting = page.waitForResponse(r =>
    new URL(r.url()).pathname === "/api/load" && r.request().method() === "POST");
  await page.locator("#loadGame").setInputFiles({
    name: "resume.json", mimeType: "application/json", buffer: Buffer.from(save_text),
  });
  const response = await waiting;
  assert.equal(response.ok(), true, await response.text());
  const view = await response.json();
  await page.waitForFunction(() => typeof state !== "undefined" && !busy);
  return {save_text, view};
}

module.exports = {
  advanceUntil, definitionMap, fieldCount, findSeed, idleAction,
  isField, makeSet, playMinor, playOccupation, prepare, saveReload, setupOccupation, openBrowser,
};
