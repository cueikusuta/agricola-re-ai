"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {connectBrowser} = require("./support/browser.cjs");

const origin = process.env.AGRICOLA_WEB_URL || "http://127.0.0.1:8787/";
const cardId = "A003";

test("A003: choose three in the browser and keep the same optional draw across reload", {timeout:90000}, async t => {
  const executablePath = process.env.AGRICOLA_CHROME_BIN;
  const browser = await connectBrowser({
    ...(executablePath ? {executablePath} : {channel:"chrome"}), headless:true,
  });
  t.after(() => browser.close());
  const page = await browser.newPage({locale:"ja-JP", viewport:{width:1280,height:850}});
  const errors = [];
  page.on("pageerror", error => errors.push(error.message));

  async function body(response) {
    assert.ok(response.ok(), await response.text());
    return response.json();
  }
  async function post(path, data) {
    return body(await page.request.post(new URL(path, origin).href, {data}));
  }
  async function uiPost(path, act) {
    const [response] = await Promise.all([
      page.waitForResponse(r => new URL(r.url()).pathname === path && r.request().method() === "POST"),
      act(),
    ]);
    const view = await body(response);
    await page.waitForFunction(() => !busy);
    return {view, payload:response.request().postDataJSON()};
  }
  const save = async () => (await post("/api/save", {})).save_text;
  async function load(text) {
    return (await uiPost("/api/load", () => page.locator("#loadGame").setInputFiles({
      name:"paper-knife.json", mimeType:"application/json", buffer:Buffer.from(text),
    }))).view;
  }

  await page.goto(origin);
  await page.waitForFunction(() => !!state && !busy);
  const standard = await post("/api/new", {players:2, seed:42, budget:1, preset:"implemented"});
  const paperKnife = standard.card_definitions.find(card => card.id === cardId);
  assert.ok(paperKnife, "use the normal dealt Paper Knife definition");
  const fillers = (kind, count) => Array.from({length:count}, (_, i) => ({
    id:"A003Fixture_" + kind + "_" + i, kind, cost:[], points:0, effects:[],
  }));
  const card_set = {definitions:[paperKnife, ...fillers("occupation", 14), ...fillers("minor_improvement", 13)]};

  let selectOffer;
  for (let seed=1; !selectOffer && seed<=24; seed++) {
    const start = await post("/api/new", {players:2, seed, budget:1, extra:false, card_set});
    const open = view => view.available || view.legal;
    if (!start.hand.includes(cardId) || !open(start).includes("forest")) continue;
    const withWood = await post("/api/play", {space:"forest", detail:"None"});
    if (!open(withWood).includes("meeting_place") || withWood.decision || withWood.harvest) continue;
    const offer = await post("/api/play", {space:"meeting_place", detail:{PlayMinor:{card_id:cardId}}});
    assert.equal(offer.decision?.type, "a003_select");
    selectOffer = offer.decision;
  }
  assert.ok(selectOffer, "find a legal game with wood and a free Meeting Place");
  await page.reload();
  await page.waitForFunction(() => state?.decision?.type === "a003_select" && !busy);
  assert.equal(selectOffer.count, 3);
  const boxes = page.locator('#actions input[type="checkbox"]');
  assert.equal(await boxes.count(), 7, "each held occupation has one checkbox");
  const draw = page.getByRole("button", {name:"抽選する", exact:true});
  assert.equal(await draw.isEnabled(), false);
  const positions = [1, 3, 6];
  for (const index of positions.slice(0, 2)) await boxes.nth(index).check();
  assert.equal(await draw.isEnabled(), false, "two cards are not a legal selection");
  await boxes.nth(positions[2]).check();
  assert.equal(await draw.isEnabled(), true);
  await boxes.nth(0).check();
  assert.equal(await draw.isEnabled(), false, "four cards are not a legal selection");
  await boxes.nth(0).uncheck();
  const cards = positions.map(index => selectOffer.eligible[index]);
  const drawn = await uiPost("/api/decision", () => draw.click());
  assert.deepEqual(drawn.payload.paper_knife, {answer:"select", cards});
  assert.equal(drawn.view.decision.type, "a003_drawn");
  const chosen = drawn.view.decision.card;
  assert.ok(cards.includes(chosen), "draw only from the owner's three choices");
  const held = await save();
  assert.equal((await load(held)).decision.card, chosen);
  await page.reload();
  await page.waitForFunction(card => state?.decision?.card === card && !busy, chosen);

  const take = await uiPost("/api/decision", () => page.getByRole("button", {name:"無料で出す", exact:true}).click());
  assert.equal(take.payload.paper_knife.play, true);
  assert.ok(take.view.public.players[0].played_cards.includes(chosen));
  assert.equal(take.view.hand.includes(chosen), false);
  let game = JSON.parse(await save()).game;
  assert.equal(game.cards.hands[1].includes(cardId), true);
  assert.equal(game.cards.hands[1].includes(chosen), false);

  assert.equal((await load(held)).decision.card, chosen);
  const decline = await uiPost("/api/decision", () => page.getByRole("button", {name:"手札に残す", exact:true}).click());
  assert.equal(decline.payload.paper_knife.play, false);
  assert.ok(decline.view.hand.includes(chosen));
  assert.equal(decline.view.public.players[0].played_cards.includes(chosen), false);
  game = JSON.parse(await save()).game;
  assert.equal(game.cards.hands[1].includes(cardId), true);
  assert.equal(game.cards.hands[1].includes(chosen), false);
  assert.deepEqual(errors, []);
});
