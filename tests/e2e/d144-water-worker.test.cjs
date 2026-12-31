"use strict";
const assert = require("node:assert/strict");
const {test} = require("node:test");
const {connectBrowser} = require("./support/browser.cjs");
const {
  BASE, advanceUntil, apiFor, dealWithCards, finishHarvestApi, idleAction,
  fillPasture, openSpace, owner, placeWithUi, playOccupationWithUi, reload,
  setupOccupation, state, uiPost,
} = require("./support/card-batch1.cjs");
const id = "D144";
const setup = "E2E_SETUP_D144";
const url = route => new URL(route, BASE).href;
const actor = view => (view.harvest?.preview ?? view.public).players[0];
const roundFour = {
  majorimprovement: "major_improvement", fencing: "fencing",
  grainutilization: "grain_utilization", sheepmarket: "sheep_market",
};

test("D144 Water Worker: base action bonuses, actual R4 revealed space and repeated use", {
  timeout: 360000,
}, async t => {
  const chrome = process.env.AGRICOLA_CHROME_BIN;
  const browser = await connectBrowser({
    ...(chrome ? {executablePath: chrome} : {channel: "chrome"}), headless: true,
  });
  t.after(() => browser.close());
  const page = await browser.newPage({locale: "ja-JP", viewport: {width:1280,height:850}});
  const errors = [];
  page.on("pageerror", error => errors.push(error.message));
  await page.goto(BASE);
  await page.waitForFunction(() => !!state && !busy);
  const api = apiFor(page);
  const support = setupOccupation(setup, {wood: 20, clay: 15, stone: 15, grain: 4, food: 30});
  let view = (await dealWithCards(api, {players: 3, cardIds: [id, setup],
    overrides: {[setup]: support}})).view;
  const quiet = v => idleAction(v, ["fishing","reed_bank","day_laborer"]) ?? idleAction(v);
  async function reach(space, minRound = 1) {
    view = await advanceUntil(api, view, v => !v.harvest && !v.decision &&
      v.public.round >= minRound && v.legal.includes(space), quiet);
  }
  await reach("lessons");
  await reload(page);
  view = (await playOccupationWithUi(page, setup)).view;
  view = await finishHarvestApi(api, view);
  await reach("lessons");
  await reload(page);
  view = (await playOccupationWithUi(page, id)).view;
  assert.ok(actor(view).played_cards.includes(id));
  view = await finishHarvestApi(api, view);

  async function canonical() {
    const raw = (await api("/api/save", {})).save_text;
    const saved = JSON.parse(raw);
    const response = await page.request.post(url("/api/load"), {
      headers: {"content-type":"application/json"}, data:raw,
    });
    assert.ok(response.ok(), await response.text());
    assert.deepEqual((await response.json()).public, view.public);
    const again = JSON.parse((await api("/api/save", {})).save_text);
    assert.deepEqual(again.game.public, saved.game.public);
    assert.equal(again.game.log.integrity_hash, saved.game.log.integrity_hash);
    await reload(page);
    assert.deepEqual((await state(page)).public, view.public);
  }

  for (const space of ["fishing","reed_bank","day_laborer","clay_pit"]) {
    await reach(space);
    const before = owner(view).supply.reed;
    const native = space === "reed_bank" ? view.public.accumulations[space] : 0;
    await reload(page);
    const result = await placeWithUi(page, space);
    assert.equal(result.payload.space, space);
    assert.equal(actor(result.view).supply.reed, before + native + Number(space !== "clay_pit"));
    view = await finishHarvestApi(api, result.view);
  }
  // Two legal ploughs guarantee a legal sowing option if Grain Utilization
  // happened to be the fourth revealed round card.
  const fieldCells = [];
  for(let k=0; k<2; k++){
    await reach("farmland");
    const cell = view.detail_hints.farmland.plow_cells[0];
    assert.ok(Number.isInteger(cell));
    view = await api("/api/play", {space:"farmland",detail:{Plow:{cell}}});
    assert.ok(actor(view).farm[cell].tile.Field);
    view = await finishHarvestApi(api, view);
    fieldCells.push(cell);
  }
  view = await advanceUntil(api, view, v => !v.harvest && !v.decision &&
    v.public.round >= 4, quiet);
  assert.ok(view.public.revealed.length >= 4);
  const fourth = view.public.revealed[3];
  const target = roundFour[String(fourth).replace(/_/g,"").toLowerCase()];
  assert.ok(target, "the actual R4 card must be one of the first-stage spaces");
  let last = 0;
  for (let k=0;k<2;k++) {
    await reach(target,last+1);
    const before = owner(view).supply.reed;
    last = view.public.round;
    let major;
    if(target === "major_improvement"){
      for (const improvement of ["fireplace2","fireplace3","hearth4","hearth5","pottery","joinery","clay_oven","stone_oven"]){
        const preview=await page.request.post(url("/api/preview"),{data:{kind:"work",space:target,
          detail:{BuyWithMode:{improvement,instant_baking:[],mode:"Pay"}}}});
        if(preview.ok()&&(await preview.json()).legal){major=improvement;break;}
      }
      assert.ok(major);
    }
    await reload(page);
    await openSpace(page,target);
    if(target==="major_improvement"){
      await page.locator("#buyKind").selectOption("major");
      await page.locator("#buy").selectOption(major);
      await page.locator("#mode").selectOption("Pay");
    }else if(target==="fencing"){
      await fillPasture(page);
    }else if(target==="grain_utilization"){
      await page.locator("#plants").fill(fieldCells[k]+":grain");
    }else if(target==="sheep_market"){
      await page.locator("#discard").fill(String(view.public.animal_accumulations[target]));
    }
    const result=await uiPost(page,"/api/play",()=>page.locator("#confirm").click());
    assert.equal(result.payload.space,target);
    // Chosen majors deliberately exclude reed-cost Basketry/Well purchases.
    assert.equal(actor(result.view).supply.reed,before+1,
      "each use of the exact R4 action card grants one reed, not merely at R4");
    view=await finishHarvestApi(api,result.view);
    await canonical();
  }
  assert.deepEqual(errors,[]);
});
