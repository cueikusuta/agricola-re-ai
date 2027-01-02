"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {connectBrowser} = require("./support/browser.cjs");

const base = process.env.AGRICOLA_WEB_URL || "http://127.0.0.1:8787/";
const chrome = process.env.AGRICOLA_CHROME_BIN;

async function api(page, path, data) {
  const response = await page.request.post(new URL(path, base).href, {data: data ?? {}});
  const text = await response.text();
  assert.equal(response.ok(), true, path + ": " + text);
  return JSON.parse(text);
}

async function implementedDefinitions(page) {
  const view = await api(page, "/api/new", {players: 2, seed: 42, budget: 1, preset: "implemented"});
  return new Map(view.card_definitions.map(card => [card.id, card]));
}

const filler = (kind, i) => ({id: "F_" + kind + "_" + i, kind, cost: [], points: 0, effects: []});

function cardSet(definitions) {
  return {definitions: [
    ...definitions,
    ...Array.from({length: 14}, (_, i) => filler("occupation", i)),
    ...Array.from({length: 14}, (_, i) => filler("minor_improvement", i)),
  ]};
}

async function deal(page, definitions, needed) {
  for (let seed = 1; seed <= 20; seed++) {
    const view = await api(page, "/api/new", {players: 2, seed, budget: 1, card_set: cardSet(definitions)});
    if (needed.every(id => view.hand.includes(id))) return {view, seed};
  }
  throw new Error("no seed dealt " + needed.join(", "));
}

async function openSpace(page, space) {
  const tile = page.locator('#actions button[data-space="' + space + '"]');
  for (let i = 0; i < 12 && !await tile.isVisible(); i++) {
    const next = page.locator("#actionNav").getByRole("button", {name: "次へ", exact: true});
    await next.click();
  }
  assert.equal(await tile.isVisible(), true, space + " should be offered");
  await tile.click();
}

test("B041: playing the minor from the Web offers and sends the round-space order", async t => {
  const browser = await connectBrowser({
    ...(chrome ? {executablePath: chrome} : {channel: "chrome"}), headless: true,
  });
  t.after(() => browser.close());
  const page = await browser.newPage({locale: "ja-JP", viewport: {width: 1280, height: 850}});
  page.setDefaultTimeout(12000);

  const defs = await implementedDefinitions(page);
  const b041 = defs.get("B041");
  assert.ok(b041, "B041 is in the implemented catalog");
  const simplified = {...b041, cost: []};
  simplified.effects = (simplified.effects || []).filter(effect => !effect.Prerequisite);
  await deal(page, [simplified], ["B041"]);
  await page.goto(base);
  await page.waitForFunction(() => !!state && !busy);

  await openSpace(page, "meeting_place");
  await page.locator("#minor").selectOption("B041");
  assert.ok(await page.locator("#minorOrder").isVisible(), "the order select appears for B041");
  await page.locator("#minorOrder").selectOption("1");

  const sent = page.waitForResponse(r =>
    new URL(r.url()).pathname === "/api/play" && r.request().method() === "POST");
  await page.locator("#confirm").click();
  const response = await sent;
  const text = await response.text();
  assert.equal(response.ok(), true, text);
  const body = response.request().postDataJSON();
  assert.deepEqual(body.detail, {
    PlayMinorRoundSpaceOrder: {
      card_id: "B041",
      first_payload: {animal: {animal: "boar", amount: 1}},
    },
  }, "the selected first payload is sent explicitly");
  const next = JSON.parse(text);
  assert.ok(next.public.players[0].played_cards.includes("B041"));
});
