"use strict";

const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const {test} = require("node:test");
const {gunzipSync} = require("node:zlib");
const {connectBrowser} = require("./support/browser.cjs");

const baseUrl = process.env.AGRICOLA_WEB_URL || "http://127.0.0.1:8787/";
// Replayable four-seat games from an experimental deck. All begin with
// E018 already in play; R7 and C098 are immediately before harvest.
// Store the identical deck only once. Join the original save text, without
// rounding any of its 64-bit seeds through JavaScript Number.
const {deck, games} = JSON.parse(gunzipSync(fs.readFileSync(
  path.join(__dirname, "fixtures", "e018-web-saves.json.gz"),
)));
const describe = (value) => JSON.stringify(value).slice(0, 320);

function workResponse(page, endpoint) {
  return page.waitForResponse(r =>
    new URL(r.url()).pathname === endpoint && r.request().method() === "POST");
}

async function confirm(page, endpoint) {
  const sent = workResponse(page, endpoint);
  await page.waitForFunction(() => {
    const button = document.querySelector("#confirm");
    if (!document.querySelector("#editor").open || !button || button.disabled) return false;
    button.click();
    return true;
  });
  const response = await sent;
  assert.equal(response.ok(), true, (await response.text()).slice(0,240));
  await page.waitForFunction(() => !document.querySelector("#editor").open);
  return response.json();
}

async function clickInPage(page, selector) {
  await page.waitForFunction(selector => {
    const element = document.querySelector(selector);
    if (!element || element.disabled) return false;
    element.click();
    return true;
  }, selector);
}

async function clickButton(page, label) {
  await page.waitForFunction(label => {
    const button = [...document.querySelectorAll("#actions button")]
      .find(button => button.textContent.trim() === label);
    if (!button || button.disabled) return false;
    button.click();
    return true;
  }, label);
}

async function pick(page, selector, value) {
  await page.waitForFunction(({selector, value}) => {
    const editor = document.querySelector("#editor");
    const select = document.querySelector(selector);
    if (!editor.open || !select || ![...select.options].some(option => option.value === value)) return false;
    select.value = value;
    select.dispatchEvent(new Event("change", {bubbles: true}));
    return true;
  }, {selector, value});
}

async function disabled(page, selector) {
  const handle = await page.waitForFunction(selector => {
    const element = document.querySelector(selector);
    return element ? [element.disabled] : null;
  }, selector);
  return (await handle.jsonValue())[0];
}

async function load(page, save) {
  // Wait for the initial state request after navigation before using the
  // game's single-request editor.
  await page.waitForFunction(() => state !== null && !busy);
  const sent = workResponse(page, "/api/load");
  await page.locator("#loadGame").setInputFiles({
    name: "seed-almanac-test-save.json",
    mimeType: "application/json",
    buffer: Buffer.from(save),
  });
  const response = await sent;
  assert.equal(response.ok(), true, (await response.text()).slice(0,240));
  await page.waitForFunction(() =>
    document.querySelector("#saveStatus").textContent.startsWith("読み込みました"));
  return response.json();
}

async function get(page) {
  const response = await page.request.get(new URL("/api/state", baseUrl).href);
  assert.equal(response.ok(), true);
  return response.json();
}

function post(page, route, data) {
  return page.request.post(new URL(route, baseUrl).href, {data});
}

async function localSave(page) {
  const response = await post(page, "/api/save", {});
  assert.equal(response.ok(), true, (await response.text()).slice(0,240));
  return (await response.json()).save_text;
}

function committedView(view) {
  return {board: view.public, hand: view.hand, history: view.last_actions};
}

async function openMinor(page, id) {
  await page.waitForFunction(id => {
    const editor = document.querySelector("#editor");
    if (editor.open) {
      const select = document.querySelector("#minor");
      if (!select || ![...select.options].some(option => option.value === id)) return false;
      select.value = id;
      select.dispatchEvent(new Event("change", {bubbles: true}));
      return true;
    }
    const tile = document.querySelector('#actions button[data-space="meeting_place"]');
    if (tile) {
      if (!tile.dataset.capyOpened) {
        tile.dataset.capyOpened = "1";
        tile.click();
      }
      return false;
    }
    const next = [...document.querySelectorAll("#actionNav button")]
      .find(button => button.textContent.trim() === "次へ");
    if (!next || next.disabled) throw new Error("Meeting Place should be available in the fixture");
    next.click();
    return false;
  }, id);
}

async function previewWithoutCommit(page, before) {
  const sent = workResponse(page, "/api/preview");
  await clickInPage(page, "#actionPreview");
  const result = await sent;
  assert.deepEqual(await result.json(), {legal: true});
  const after = await get(page);
  assert.deepEqual(committedView(after), committedView(before));
  assert.equal(after.decision, null);
}

async function reject(page,route,payload,before){
  const res = await post(page,route,payload);
  assert.equal(res.ok(),false,route+" must reject "+JSON.stringify(payload));
  const after = await get(page);
  assert.deepEqual(after,before);
}
async function openOffer(page,kind,grant,initial,previous = {}){

  await openMinor(page,["R7","C098"].includes(kind)?"D066":kind);
  await previewWithoutCommit(page,initial);
  let view = await confirm(page,"/api/play");
  if(kind==="D002"){
    assert.equal(view.decision.type,"dwelling_plan_renovation");
    assert.deepEqual(committedView(view),committedView(initial));
    await clickInPage(page,"#dwellingPlanDecision");
    await pick(page,"#dwellingPlanChoice",grant?"renovate":"decline");
    view=await confirm(page,"/api/decision");
  } else if(kind==="D003"){
    assert.equal(view.decision.type,"furrows_sow");
    assert.deepEqual(committedView(view),committedView(initial));
    if(previous.furrow !== undefined){
      assert.notEqual(view.decision.decision_id,previous.furrow);
      await reject(page,"/api/decision",{decision_id:previous.furrow,planting:null},view);
    }
    previous.furrow=view.decision.decision_id;
    await clickInPage(page,"#furrowsDecision");
    await pick(page,"#furrowsPlant",grant?"0":"decline");
    view=await confirm(page,"/api/decision");
  }
  assert.deepEqual(committedView(view),committedView(initial));
  assert.equal(view.decision?.type,"paid_plow",describe(view.decision));
  assert.equal(view.decision.player,0);
  assert.equal(view.decision.source_card,"E018");
  assert.equal(view.decision.food_cost,1);
  assert.ok(view.decision.valid_sites.length>=2);
  assert.ok(view.decision.valid_sites.every(n=>Number.isInteger(n)&&n>=0&&n<=14));
  assert.equal(view.harvest,null);
  assert.equal(await disabled(page,"#saveGame"),true);
  assert.equal(await disabled(page,"#quickSave"),true);
  const res = await post(page,"/api/save",{});
  assert.equal(res.ok(),false);
  assert.match((await res.json()).error,/種子図鑑/);
  return view;
}
async function answerCube(page,offer,accept,initial){
  assert.equal(offer.decision.type,"cube_cutter");
  assert.deepEqual(committedView(offer),committedView(initial));
  const sent = workResponse(page,"/api/decision");
  await clickInPage(page,accept?"#acceptCubeCutter":"#declineCubeCutter");
  const res = await sent;assert.equal(res.ok(),true,(await res.text()).slice(0,160));
  await page.waitForFunction(()=>!busy);
  const feed = await res.json();
  assert.deepEqual(committedView(feed),committedView(initial));
  return feed;
}
async function choose(page,accept,offer) {
  const cell = offer.decision.valid_sites.at(-1);
  await clickInPage(page,"#paidPlowDecision");
  await pick(page,"#paidPlowCell",accept?String(cell):"decline");
  return confirm(page,"/api/decision");
}
async function openAndConfirmHarvest(page) {
  await clickButton(page,"収穫の詳細を指定");
  return confirm(page,"/api/harvest");
}
async function cancel(page) {
  const sent = workResponse(page,"/api/decision");
  await clickInPage(page,"#cancelPaidPlow");
  const res = await sent;assert.equal(res.ok(),true,(await res.text()).slice(0,160));await page.waitForFunction(()=>!busy);
  return res.json();
}
const count = p => p.farm.filter(c => c.tile?.Field).length;

test("E018: only an explicit paid plow or decline may finish a minor play",async t=>{
  const browser = await connectBrowser();
  t.after(()=>browser.close());
  const page = await browser.newPage({viewport:{width:1130,height:810}});
  await page.goto(baseUrl);
  for(const kind of ["D066","D002","D003","R7","C098"]){
    const options = ["D002","D003","C098"].includes(kind)?[false,true]:[false];
    for (const grant of options) for (const accept of [false, true]) {
      const label = kind + " companion=" + grant + " paid=" + accept;
      await t.test(label, async()=>{
        await page.setViewportSize(kind==="D003"?{width:420,height:820}:{width:1130,height:810});
        const previous = {};
        const initial = await load(page,games[kind].join(deck));
        const initialText = await localSave(page);
        let view = await openOffer(page,kind,grant,initial,previous);
        const stale = view.decision.decision_id;
        const cell = view.decision.valid_sites.at(-1);
        if(!accept&&!grant){
          for(const data of [
            {paid_plow:true,decision_id:stale,cell:14},
            {paid_plow:true,decision_id:stale,cell:-1},
            {paid_plow:true,decision_id:stale,cell:[cell]},
            {paid_plow:true,decision_id:stale,cell,player:1},
            {paid_plow:true,decision_id:stale,cancel:true,cell},
            {paid_plow:true,decision_id:stale},
            {decision_id:stale,cell},
          ])await reject(page,"/api/decision",data,view);
          await reject(page,"/api/harvest",{feeding:{}},view);
          await clickInPage(page,"#paidPlowDecision");
          const stayedOpen = await page.waitForFunction(() => {
            const editor = document.querySelector("#editor");
            const button = document.querySelector("#confirm");
            if (!editor.open || !button) return null;
            button.click();
            return editor.open;
          }).then(handle => handle.jsonValue());
          assert.equal(stayedOpen,true);
          await page.evaluate(() => document.querySelector("#editor").close());
          assert.deepEqual(await get(page),view);
          const reverted = await cancel(page);
          assert.deepEqual(committedView(reverted),committedView(initial));
          assert.equal(await localSave(page),initialText);
          view=await openOffer(page,kind,grant,initial,previous);
          assert.notEqual(view.decision.decision_id,stale);
          await reject(page,"/api/decision",{paid_plow:true,decision_id:stale,cell},view);
        }
        let after = await choose(page,accept,view);
        const human = initial.public.players[0];
        if(["R7","C098"].includes(kind)){
          if(kind==="C098")after=await answerCube(page,after,grant,initial);
          assert.equal(after.harvest.phase,"feeding");
          assert.deepEqual(committedView(after),committedView(initial));
          const feed = after.harvest.preview.players[0];
          assert.equal(count(feed),count(human)+Number(accept));
          // E107 awards a food for the second field, offsetting the plow cost.
          assert.equal(feed.supply.food,human.supply.food-Number(grant));
          assert.equal(feed.supply.wood,human.supply.wood-Number(grant));
          if(accept) assert.ok(feed.farm[cell].tile.Field);
          assert.equal(await disabled(page,"#saveGame"),true);
          if(!accept&&kind==="R7"){
            assert.deepEqual(committedView(await cancel(page)),committedView(initial));
            assert.equal(await localSave(page),initialText);
            view=await openOffer(page,kind,grant,initial,previous);after=await choose(page,accept,view);
          }
          after=await openAndConfirmHarvest(page);
          assert.equal(after.harvest.phase,"breeding");
          assert.deepEqual(committedView(after),committedView(initial));
          assert.equal(count(after.harvest.preview.players[0]),count(human)+Number(accept));
          after=await openAndConfirmHarvest(page);
          assert.equal(after.public.round,8);
        }
        assert.equal(after.decision,null);
        assert.equal(after.harvest,null);
        const owner = after.public.players[0];
        assert.equal(count(owner),count(human)+Number(accept));
        if(accept)assert.ok(owner.farm[cell].tile.Field);
        if(!["R7","C098"].includes(kind))assert.equal(owner.supply.food,human.supply.food-(kind==="D002"?1:0)-Number(accept));
        assert.equal(await disabled(page,"#saveGame"),false);
        assert.equal(await disabled(page,"#quickSave"),false);
        const save = await localSave(page);
        const state = JSON.parse(save).game;
        const plows = state.log.events.filter(e=>e.kind==="pending_resolution"&&JSON.stringify(e.payload).toLowerCase().includes("plow_fields"));
        assert.equal(plows.length,1,describe(state.log.events.slice(-6).map(e=>e.payload?.PendingResolution)));
        if(kind==="D002"||kind==="D003")assert.deepEqual(state.cards.hands.map(h=>h.includes(kind)),[false,true,false,false]);
        const restored = await load(page,save);
        assert.deepEqual(committedView(restored),committedView(after));
        assert.equal(await localSave(page),save);
        await reject(page,"/api/decision",{paid_plow:true,decision_id:view.decision.decision_id,cell},restored);
      });
    }
  }
});
