"use strict";

const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const {test} = require("node:test");
const {gunzipSync} = require("node:zlib");
const {connectBrowser} = require("./support/browser.cjs");
const {createProbe} = require("./support/probe-timings.cjs");
const __probe = createProbe();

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
  await page.locator("#confirm").click();
  const response = await sent;
  assert.equal(response.ok(), true, (await response.text()).slice(0,240));
  await page.locator("#editor").waitFor({state: "hidden"});
  return response.json();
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
  const meeting = page.locator('#actions button[data-space="meeting_place"]');
  for (let i = 0; i < 8 && !await meeting.isVisible(); i += 1) {
    const next = page.locator("#actionNav").getByRole("button", {name: "次へ", exact: true});
    assert.equal(await next.isEnabled(), true, "Meeting Place should be available in the fixture");
    await next.click();
  }
  await meeting.click();
  await page.locator("#minor").selectOption(id);
}

async function previewWithoutCommit(page, before) {
  const sent = workResponse(page, "/api/preview");
  await page.locator("#actionPreview").click();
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
    await page.locator("#dwellingPlanDecision").click();
    await page.locator("#dwellingPlanChoice").selectOption(grant?"renovate":"decline");
    view=await confirm(page,"/api/decision");
  } else if(kind==="D003"){
    assert.equal(view.decision.type,"furrows_sow");
    assert.deepEqual(committedView(view),committedView(initial));
    if(previous.furrow !== undefined){
      assert.notEqual(view.decision.decision_id,previous.furrow);
      await reject(page,"/api/decision",{decision_id:previous.furrow,planting:null},view);
    }
    previous.furrow=view.decision.decision_id;
    await page.locator("#furrowsDecision").click();
    await page.locator("#furrowsPlant").selectOption(grant?"0":"decline");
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
  assert.equal(await page.locator("#saveGame").isDisabled(),true);
  assert.equal(await page.locator("#quickSave").isDisabled(),true);
  const res = await post(page,"/api/save",{});
  assert.equal(res.ok(),false);
  assert.match((await res.json()).error,/種子図鑑/);
  return view;
}
async function answerCube(page,offer,accept,initial){
  assert.equal(offer.decision.type,"cube_cutter");
  assert.deepEqual(committedView(offer),committedView(initial));
  const sent = workResponse(page,"/api/decision");
  await page.locator(accept?"#acceptCubeCutter":"#declineCubeCutter").click();
  const res = await sent;assert.equal(res.ok(),true,(await res.text()).slice(0,160));
  await page.waitForFunction(()=>!busy);
  const feed = await res.json();
  assert.deepEqual(committedView(feed),committedView(initial));
  return feed;
}
async function choose(page,accept,offer) {
  const cell = offer.decision.valid_sites.at(-1);
  await page.locator("#paidPlowDecision").click();
  await page.locator("#paidPlowCell").selectOption(accept?String(cell):"decline");
  return confirm(page,"/api/decision");
}
async function openAndConfirmHarvest(page) {
  await page.getByRole("button",{name:"収穫の詳細を指定",exact:true}).click();
  return confirm(page,"/api/harvest");
}
async function cancel(page) {
  const sent = workResponse(page,"/api/decision");
  await page.locator("#cancelPaidPlow").click();
  const res = await sent;assert.equal(res.ok(),true,(await res.text()).slice(0,160));await page.waitForFunction(()=>!busy);
  return res.json();
}
const count = p => p.farm.filter(c => c.tile?.Field).length;
confirm = __probe.wrap("confirm", confirm);
load = __probe.wrap("load", load);
get = __probe.wrap("get", get);
post = __probe.wrap("post", post);
localSave = __probe.wrap("localSave", localSave);
openMinor = __probe.wrap("openMinor", openMinor);
previewWithoutCommit = __probe.wrap("preview", previewWithoutCommit);
reject = __probe.wrap("reject", reject);
openOffer = __probe.wrap("offer", openOffer);
answerCube = __probe.wrap("answerCube", answerCube);
choose = __probe.wrap("choose", choose);
openAndConfirmHarvest = __probe.wrap("harvest", openAndConfirmHarvest);
cancel = __probe.wrap("cancel", cancel);

test("E018: only an explicit paid plow or decline may finish a minor play",async t=>{
  const browser = await connectBrowser();
  t.after(()=>browser.close());
  t.after(()=>__probe.report("e018"));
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
          await page.locator("#paidPlowDecision").click();
          await page.locator("#confirm").click();
          await page.locator("#editor").waitFor({state:"visible"});
          await page.keyboard.press("Escape");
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
          assert.equal(await page.locator("#saveGame").isDisabled(),true);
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
        assert.equal(await page.locator("#saveGame").isEnabled(),true);
        assert.equal(await page.locator("#quickSave").isEnabled(),true);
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
