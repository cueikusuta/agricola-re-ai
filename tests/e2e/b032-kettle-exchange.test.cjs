"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {connectBrowser} = require("./support/browser.cjs");

const origin = process.env.AGRICOLA_WEB_URL || "http://127.0.0.1:8787/";
const cardId = "B032";
const exchanges = view => (view.free_action_hints?.exchanges || [])
  .filter(action => action.CardAnytime?.card_id === cardId);

test("B032: ordinary play offers and settles all three Kettle exchanges", {timeout:120000}, async t => {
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
  async function load(content) {
    return (await uiPost("/api/load", () => page.locator("#loadGame").setInputFiles({
      name:"kettle-normal-play.json", mimeType:"application/json", buffer:Buffer.from(content),
    }))).view;
  }
  async function finishHarvest(view) {
    await page.reload();
    await page.waitForFunction(phase => state?.harvest?.phase === phase && !busy, view.harvest.phase);
    while (view.harvest) {
      await page.getByRole("button", {name:"収穫の詳細を指定", exact:true}).click();
      view = (await uiPost("/api/harvest", () => page.locator("#confirm").click())).view;
    }
    return view;
  }

  await page.goto(origin);
  await page.waitForFunction(() => !!state && !busy);
  const standard = await post("/api/new", {players:2, seed:42, budget:1, preset:"implemented"});
  const actual = standard.card_definitions.find(card => card.id === cardId);
  assert.ok(actual, "use B032 from the real two-player card pool");
  const filler = (kind, index) => ({
    id:"B032_" + kind + "_" + index,
    kind, cost:[], points:0,
    effects:[{Prerequisite:{rule:{minimum_round:14}}}],
  });
  const card_set = {definitions:[
    actual,
    ...Array.from({length:14}, (_, i) => filler("occupation", i)),
    ...Array.from({length:13}, (_, i) => filler("minor_improvement", i)),
  ]};
  let ready;
  for (let seed=1; !ready && seed<=16; seed++) {
    let view = await post("/api/new", {players:2, seed, budget:1, extra:false, card_set});
    if (!view.hand.includes(cardId)) continue;
    let field = null;
    let seeded = false;
    for (let step=0; step<18 && view.public.round<=9; step++) {
      if (view.harvest) view = await finishHarvest(view);
      assert.equal(view.decision, null);
      const owner = view.public.players[0];
      if (owner.supply.grain >= 5 && exchanges(view).length === 3) {
        ready = await save();
        break;
      }
      const have = space => view.legal.includes(space);
      let space, detail = "None";
      if (field === null && have("farmland")) {
        [field] = view.detail_hints.farmland.plow_cells;
        assert.ok(Number.isInteger(field));
        space = "farmland";
        detail = {Plow:{cell:field}};
      } else if (!seeded && field !== null && owner.supply.grain && have("grain_utilization")) {
        space = "grain_utilization";
        detail = {SowDetailed:{plantings:[{cell:field,crop:"grain"}],baking:[]}};
        seeded = true;
      } else if (!owner.supply.clay && view.hand.includes(cardId) && have("clay_pit")) {
        space = "clay_pit";
      } else if (seeded && owner.supply.clay && view.hand.includes(cardId) && have("meeting_place")) {
        space = "meeting_place";
        detail = {PlayMinor:{card_id:cardId}};
      } else if (have("grain_seeds")) {
        space = "grain_seeds";
      } else {
        space = ["fishing","day_laborer","meeting_place","reed_bank","forest","clay_pit"].find(have);
      }
      if (!space) break;
      view = await post("/api/play", {space,detail});
    }
  }
  assert.ok(ready, "legally plow, sow, play B032 and accumulate five loose wheat");

  for (const [index, cost, gain, points] of [[0,1,3,0],[1,3,4,1],[2,5,5,2]]) {
    const before = await load(ready);
    const i = before.free_action_hints.exchanges.findIndex(action =>
      action.CardAnytime?.card_id === cardId &&
      action.CardAnytime.payload.rate_mix[0][0] === index);
    assert.ok(i >= 0, "the corresponding server option has a discrete RateMix");
    await page.locator("#free").click();
    const choice = page.locator('#freeKind option[value="exchange:' + i + '"]');
    const label = new RegExp("B032.*麦" + cost + " → 食料" + gain
      + (points ? " .*ボーナス" + points + "点$" : "$"));
    assert.match(await choice.textContent({timeout:5000}), label);
    await page.locator("#freeKind").selectOption("exchange:" + i);
    assert.match(await page.locator("#freeExchangeDetail").textContent(), label);
    const {view:after, payload} = await uiPost("/api/free", () => page.locator("#confirm").click());
    assert.deepEqual(payload.action, before.free_action_hints.exchanges[i]);
    const priorOwner = before.public.players[0], owner = after.public.players[0];
    assert.equal(owner.supply.grain, priorOwner.supply.grain-cost);
    assert.equal(owner.supply.food, priorOwner.supply.food+gain);
    assert.equal(owner.bonus_points ?? 0, (priorOwner.bonus_points ?? 0)+points);
    assert.deepEqual(after.public.workers_placed, before.public.workers_placed);
    assert.deepEqual(after.public.players[1], before.public.players[1]);
    const saved = await save();
    assert.deepEqual((await load(saved)).public.players[0], owner);
  }
  assert.deepEqual(errors, []);
});
