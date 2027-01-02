"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {connectBrowser} = require("./support/browser.cjs");
const {
  BASE, apiFor, dealWithCards, idleAction, playOccupationWithUi, reload, uiPost,
} = require("./support/card-batch1.cjs");

const CARD = "C139";
const feed = {
  priorities: ["stored_food","joinery","pottery","basketry","vegetables","grain","sheep","boar","cattle"],
  preserve_pairs_first: true,
  extra_crafting: [],
};
let probe;
const url = path => new URL(path, BASE).href;
const owner = view => (view.harvest?.preview ?? view.public).players[0];
const stage = view => typeof view.harvest?.decision_id === "number"
  ? {cube_cutter:true, decision_id:view.harvest.decision_id} : {};
async function serverView(page) {
  const res = await page.request.get(url("/api/state"));
  assert.ok(res.ok(), await res.text());
  return res.json();
}
async function settle(api, v) {
  for (let i = 0; i < 10 && (v.harvest || v.decision); i++) {
    if (v.decision) {
      assert.equal(v.decision.type, "cube_cutter");
      v = await api("/api/decision", {cube_cutter:true, decision_id:v.decision.decision_id, confirmed:false});
    } else if (v.harvest.phase === "feeding") {
      v = await api("/api/harvest", {...stage(v), feeding:feed});
    } else {
      v = await api("/api/harvest", {...stage(v), breeding:{births:[]}});
    }
  }
  assert.equal(v.harvest, null);
  assert.equal(v.decision, null);
  return v;
}
async function work(api, v, preferWood = false) {
  const p = owner(v);
  let action;
  if (p.supply.reed < 4 && v.legal.includes("reed_bank")) action = ["reed_bank", "None"];
  else if (p.supply.food < 7 && v.legal.includes("day_laborer")) action = ["day_laborer", "None"];
  else if (p.supply.food < 7 && v.legal.includes("fishing")) action = ["fishing", "None"];
  else if (preferWood && p.supply.wood === 0 && v.legal.includes("forest")) action = ["forest", "None"];
  else action = idleAction(v);
  assert.ok(action, "ordinary available work");
  return api("/api/play", {space:action[0], detail:action[1]});
}
async function setup(t, players, cards) {
  const chrome = process.env.AGRICOLA_CHROME_BIN;
  const browser = await connectBrowser({
    ...(chrome ? {executablePath:chrome} : {channel:"chrome"}), headless:true,
  });
  t.after(() => browser.close());
  const page = await browser.newPage({locale:"ja-JP", viewport:{width:1280,height:850}});
  const errors = [];
  page.on("pageerror", error => errors.push(error.message));
  await page.goto(BASE);
  await page.waitForFunction(() => !!state && !busy);
  const rawApi = apiFor(page);
  const api = async (...a) => {
    const started = Date.now();
    try { return await rawApi(...a); } finally { probe.api += Date.now() - started; }
  };
  probe.reloadStart = Date.now();
  let v = (await dealWithCards(api, {players, cardIds:cards})).view;
  probe.deal = Date.now() - probe.reloadStart;
  for (const id of cards) {
    for (let i = 0; i < 100 && (v.harvest || v.decision || !v.legal.includes("lessons") || v.public.workers_placed[0] !== 0 || owner(v).supply.food < 2); i++) {
      v = v.harvest || v.decision ? await settle(api, v) : await work(api, v);
    }
    assert.ok(v.legal.includes("lessons") && v.hand.includes(id));
    const reloadStart = Date.now();
    await reload(page);
    probe.reload += Date.now() - reloadStart;
    const before = {...owner(v).supply};
    const playStart = Date.now();
    v = (await playOccupationWithUi(page, id)).view;
    probe.ui += Date.now() - playStart;
    if (id === CARD) {
      // C139 is the first occupation in every feeding scenario (free Lessons).
      assert.equal(owner(v).supply.reed, before.reed + 1);
      assert.equal(owner(v).supply.food, before.food + 1);
    }
    assert.ok(owner(v).played_cards.includes(id), "ordinary played " + id);
  }
  return {page, api, errors, view:v};
}
async function feedingReady(ctx, compound, cube) {
  let v = ctx.view;
  let answeredCube = false;
  for (let i = 0; i < 110; i++) {
    if (v.decision) {
      assert.equal(v.decision.type, "cube_cutter");
      assert.equal(v.decision.source_card, "C098");
      v = await ctx.api("/api/decision", {
        cube_cutter:true, decision_id:v.decision.decision_id, confirmed:false,
      });
      answeredCube = true;
      continue;
    }
    if (v.harvest) {
      if (v.harvest.phase === "feeding" && owner(v).supply.reed >= 2
          && (!compound || (v.feeding_hints?.c105_basket_carrier_purchase_available
             && v.feeding_hints?.spend_choices?.some(choice => choice.card_id === "E109")))
          && (!cube || (answeredCube && typeof v.harvest.decision_id === "number"))) {
        return v;
      }
      if (cube && v.harvest.phase === "feeding" && owner(v).supply.reed >= 2
          && typeof v.harvest.decision_id !== "number") {
        // Submit the existing pre-field plan first. If the real C098
        // decision interrupts it, choose C139 only on the later feeding
        // replan; it is not a frozen field choice.
        v = await ctx.api("/api/harvest", {feeding:feed});
        if (v.decision) continue;
      }
      v = await settle(ctx.api, v);
      answeredCube = false;
      continue;
    }
    assert.equal(v.public.finished, false);
    v = await work(ctx.api, v, cube);
  }
  throw Error("ordinary harvest with requested C139 conditions was not reached");
}
async function replay(ctx, view) {
  const saved = (await ctx.api("/api/save", {})).save_text;
  const response = await ctx.page.request.post(url("/api/load"), {
    headers:{"content-type":"application/json"}, data:saved,
  });
  assert.ok(response.ok(), await response.text());
  assert.deepEqual((await response.json()).public, view.public);
  assert.equal((await ctx.api("/api/save", {})).save_text, saved);
  assert.deepEqual(ctx.errors, []);
}
for (const scenario of ["3p repeat", "4p decline", "C105 and E109", "C098 replan"]) {
  test("C139: actual harvest feeding " + scenario + ", exact preview/commit and canonical replay", {
    timeout:240000,
  }, async t => {
    const compound = scenario === "C105 and E109";
    const cube = scenario === "C098 replan";
    const count = scenario === "4p decline" ? 0 : 2;
    const cards = compound ? [CARD,"C105","E109"] : cube ? [CARD,"C098"] : [CARD];
    probe = {api:0,reload:0,ui:0,deal:0,t0:Date.now()};
    const ctx = await setup(t, scenario === "4p decline" ? 4 : 3, cards);
    let view = await feedingReady(ctx, compound, cube);
    const before = owner(view);
    const owed = view.feeding_hints.owed_food;
    assert.equal(view.harvest.phase,"feeding");
    assert.equal(view.feeding_hints.c139_reed_units_available, before.supply.reed);
    const unmodified = await serverView(ctx.page);
    const refused = await ctx.page.request.post(url("/api/harvest"), {
      data:{...stage(view), feeding:{...feed, c139_reed_units:before.supply.reed+1}},
    });
    assert.equal(refused.ok(),false);
    assert.match(await refused.text(), /C139 conversion exceeds available reed/);
    const unchanged = await serverView(ctx.page);
    assert.deepEqual(unchanged.public,unmodified.public);
    assert.deepEqual(unchanged.harvest,unmodified.harvest);
    const reloadStart = Date.now();
    await reload(ctx.page);
    probe.reload += Date.now() - reloadStart;
    const uiStart = Date.now();
    await ctx.page.getByRole("button", {name:"収穫の詳細を指定",exact:true}).click();
    const selector = ctx.page.locator("#c139ReedUnits");
    assert.equal(await selector.inputValue(),"0");
    if(compound){
      await ctx.page.locator("#c105Buy").check();
      assert.ok(await selector.locator(`option[value="${before.supply.reed+1}"]`).count());
      await ctx.page.locator("#harvestSpend_E109").check();
      assert.equal(await selector.locator(`option[value="${before.supply.reed+1}"]`).count(),0);
    }
    if(count)await selector.selectOption(String(count));
    probe.ui += Date.now() - uiStart;
    const uiPaidStart = Date.now();
    const paid=await uiPost(ctx.page,"/api/harvest",()=>ctx.page.locator("#confirm").click());
    probe.ui += Date.now() - uiPaidStart;
    assert.equal(paid.payload.feeding.c139_reed_units??0,count);
    if(compound){
      assert.equal(paid.payload.feeding.c105_basket_carrier_purchase,true);
      assert.ok(Object.hasOwn(paid.payload.feeding.spend_choices,"E109"));
    }
    view=paid.view;
    assert.equal(view.harvest.phase,"breeding");
    const preview=owner(view);
    const reedOffset = compound ? 1-1 : 0;
    const foodOffset = compound ? -2+2 : 0;
    assert.equal(preview.supply.reed,before.supply.reed+reedOffset-count);
    assert.equal(preview.supply.food,Math.max(0,before.supply.food+foodOffset+2*count-owed));
    if(compound)assert.equal(preview.supply.wood,before.supply.wood+1);
    const expectedReed=preview.supply.reed, expectedFood=preview.supply.food;
    view=await settle(ctx.api,view);
    assert.equal(owner(view).supply.reed,expectedReed,"committed feeding matches preview");
    assert.equal(owner(view).supply.food,expectedFood,"committed food matches preview");
    await replay(ctx,view);
    console.log("PROBE C139 "+scenario,JSON.stringify({total:Date.now()-probe.t0,setup:probe.setup,api:probe.api,reload:probe.reload,ui:probe.ui,other:Date.now()-probe.t0-probe.api-probe.reload-probe.ui}));
  });
}
