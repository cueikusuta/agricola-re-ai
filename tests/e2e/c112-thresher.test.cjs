"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {chromium} = require("playwright-core");

const origin = process.env.AGRICOLA_WEB_URL || "http://127.0.0.1:8787/";

test("C112: choose payment, decline or cancel before an ordinary plow", {timeout:120000}, async t => {
  const executablePath = process.env.AGRICOLA_CHROME_BIN;
  const browser = await chromium.launch({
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
  async function uiPost(path, activate) {
    const [response] = await Promise.all([
      page.waitForResponse(r => new URL(r.url()).pathname === path && r.request().method() === "POST"),
      activate(),
    ]);
    const view = await body(response);
    await page.waitForFunction(() => !busy);
    return view;
  }
  const save = async () => (await post("/api/save", {})).save_text;
  const load = saveText => uiPost("/api/load", () => page.locator("#loadGame").setInputFiles({
    name:"thresher-normal-play.json", mimeType:"application/json", buffer:Buffer.from(saveText),
  }));

  await page.goto(origin);
  await page.waitForFunction(() => !!state && !busy);
  const standard = await post("/api/new", {players:2, seed:42, budget:1, preset:"implemented"});
  const thresher = standard.card_definitions.find(card => card.id === "C112");
  assert.ok(thresher, "C112 must come from the ordinary two-player card pool");
  const filler = (kind, index) => ({
    id:"C112_" + kind + "_" + index, kind, cost:[], points:0,
    effects:[{Prerequisite:{rule:{minimum_round:14}}}],
  });
  const card_set = {definitions:[
    thresher,
    ...Array.from({length:13}, (_, i) => filler("occupation", i)),
    ...Array.from({length:14}, (_, i) => filler("minor_improvement", i)),
  ]};
  let ready;
  for (let seed=1; !ready && seed<=16; seed++) {
    let view = await post("/api/new", {players:2, seed, budget:1, extra:false, card_set});
    if (!view.hand.includes("C112")) continue;
    for (let step=0; step<6 && view.public.round<=3; step++) {
      const player = view.public.players[0];
      assert.equal(view.decision, null);
      if (view.c112_can_buy_seed && player.supply.food >= 1 && view.legal.includes("farmland")) {
        ready = await save();
        break;
      }
      if (view.hand.includes("C112") && view.legal.includes("lessons")) {
        view = await post("/api/play", {space:"lessons",detail:{PlayOccupation:{card_id:"C112"}}});
      } else {
        const space = ["day_laborer","fishing","forest","reed_bank","clay_pit"]
          .find(candidate => view.legal.includes(candidate));
        if (!space) break;
        view = await post("/api/play", {space,detail:"None"});
      }
    }
  }
  assert.ok(ready, "obtain C112 and reach a legal plow through ordinary actions");
  for (const id of ["c112Cancel","c112Decline","c112Buy"]) {
    const before = await load(ready);
    const farmland = page.locator('#actions button[data-space="farmland"]');
    for (let i=0; i<8 && !await farmland.isVisible(); i++) {
      await page.locator("#actionNav").getByRole("button", {name:"次へ", exact:true}).click();
    }
    await farmland.click();
    const cell = Number(await page.locator("#cell").inputValue());
    const offer = await uiPost("/api/play", () => page.locator("#confirm").click());
    assert.equal(offer.decision.type, "c112_thresher");
    assert.equal(offer.harvest, null);
    assert.deepEqual(offer.public, before.public, "the displayed choice precedes paying and plowing");
    assert.match(await page.locator("#notice").textContent(), /脱穀者.*食料1.*小麦1/);
    const after = await uiPost("/api/decision", () => page.locator("#" + id).click());
    assert.equal(after.decision, null);
    if (id === "c112Cancel") {
      assert.deepEqual(after.public, before.public);
      continue;
    }
    const bought = id === "c112Buy" ? 1 : 0;
    const old = before.public.players[0], current = after.public.players[0];
    assert.equal(current.supply.grain, old.supply.grain + bought);
    assert.equal(current.supply.food, old.supply.food - bought);
    assert.notDeepEqual(current.farm[cell], old.farm[cell]);
    assert.deepEqual((await load(await save())).public, after.public);
  }
  assert.deepEqual(errors, []);
});
