"use strict";

const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const {gunzipSync} = require("node:zlib");
const {test} = require("node:test");
const {connectBrowser} = require("./support/browser.cjs");

const baseUrl = process.env.AGRICOLA_WEB_URL || "http://127.0.0.1:8787/";
const chromeBin = process.env.AGRICOLA_CHROME_BIN;
// Deterministic action logs with C098 from the real experimental registry.
const fixtures = JSON.parse(gunzipSync(fs.readFileSync(path.join(__dirname, "fixtures", "c098-web-saves.json.gz"))));

function posted(page, endpoint) {
  return page.waitForResponse(r =>
    new URL(r.url()).pathname === endpoint && r.request().method() === "POST");
}
async function json(response) {
  assert.equal(response.ok(), true, await response.text());
  return response.json();
}
async function post(page, endpoint, data) {
  return page.request.post(new URL(endpoint, baseUrl).href, {data});
}
async function state(page) {
  return json(await page.request.get(new URL("/api/state", baseUrl).href));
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
    const button = [...document.querySelectorAll("button")]
      .find(button => button.textContent.trim() === label);
    if (!button || button.disabled) return false;
    button.click();
    return true;
  }, label);
}
async function choose(page, selector, value) {
  await page.waitForFunction(({selector, value}) => {
    const select = document.querySelector(selector);
    if (!select || ![...select.options].some(option => option.value === value)) return false;
    select.value = value;
    select.dispatchEvent(new Event("change", {bubbles: true}));
    return true;
  }, {selector, value});
}
async function click(page, selector, endpoint) {
  const sent = posted(page, endpoint);
  await clickInPage(page, selector);
  const snapshot = await json(await sent);
  await page.waitForFunction(() => !busy);
  return snapshot;
}
async function submit(page, endpoint) {
  const sent = posted(page, endpoint);
  await clickInPage(page, "#confirm");
  const snapshot = await json(await sent);
  await page.waitForFunction(() => !busy && !document.querySelector("#editor").open);
  return snapshot;
}
async function load(page, save) {
  await page.waitForFunction(() => window.document && !busy);
  const sent = posted(page, "/api/load");
  await page.locator("#loadGame").setInputFiles({
    name:"c098-synthetic.json", mimeType:"application/json", buffer:Buffer.from(save),
  });
  const snapshot = await json(await sent);
  await page.waitForFunction(() => !busy && document.querySelector("#saveStatus").textContent.startsWith("読み込みました"));
  return snapshot;
}
async function save(page) {
  return (await json(await post(page, "/api/save", {}))).save_text;
}
async function reject(page, endpoint, payload) {
  const before = await state(page);
  const result = await post(page, endpoint, payload);
  assert.equal(result.ok(), false, "should not accept an obsolete/wrong step");
  assert.deepEqual(await state(page), before);
}
function committed(v) { return {public:v.public, hand:v.hand, last_actions:v.last_actions}; }
function sheep(p) {
  return p.pastures.filter(q => q.animal === "sheep").reduce((a,q)=>a+q.quantity,0)
    + p.farm.filter(c => c.stable_animal === "sheep").length + Number(p.pet === "sheep");
}
function offer(v) {
  assert.equal(v.harvest, null);
  assert.deepEqual(v.decision, {type:"cube_cutter",source_card:"C098",player:0,decision_id:v.cube_cutter_id});
  assert.ok(Number.isSafeInteger(v.cube_cutter_id));
  assert.equal(Object.hasOwn(v, "hands"), false);
  return v.cube_cutter_id;
}
async function openWork(page, name, card) {
  await page.waitForFunction(({name, card}) => {
    const tile = document.querySelector('#actions button[data-space="' + name + '"]');
    if (!tile) {
      const next = [...document.querySelectorAll("#actionNav button")]
        .find(button => button.textContent.trim() === "次へ");
      if (!next || next.disabled) throw new Error(name + " should be available");
      next.click();
      return false;
    }
    if (!card) {
      tile.click();
      return true;
    }
    if (!document.querySelector("#editor").open) {
      tile.click();
      return false;
    }
    const select = document.querySelector("#minor");
    if (!select || ![...select.options].some(option => option.value === card)) return false;
    select.value = card;
    select.dispatchEvent(new Event("change", {bubbles: true}));
    return true;
  }, {name, card: card ?? null});
}
async function step(page, breedPasture) {
  const sent = posted(page, "/api/harvest");
  await page.waitForFunction(breed => {
    const editor = document.querySelector("#editor");
    if (!editor.open) {
      const button = [...document.querySelectorAll("button")]
        .find(button => button.textContent.trim() === "収穫の詳細を指定");
      if (!button || button.disabled) return false;
      button.click();
      return false;
    }
    if (breed === null) return true;
    const select = document.querySelector("#birth_sheep");
    if (!select || ![...select.options].some(option => option.value === "Pasture:" + breed)) return false;
    select.value = "Pasture:" + breed;
    select.dispatchEvent(new Event("change", {bubbles: true}));
    return true;
  }, breedPasture === undefined ? null : breedPasture);
  await clickInPage(page, "#confirm");
  const snapshot = await json(await sent);
  await page.waitForFunction(() => !busy && !document.querySelector("#editor").open);
  return snapshot;
}
async function roundTrip(page, expected) {
  const saved = await save(page);
  assert.deepEqual(committed(await load(page, saved)), committed(expected));
  assert.equal(await save(page), saved);
  return JSON.parse(saved).game;
}

test("C098 asks the owner and stages the real harvest", async t => {
  const browser = await connectBrowser();
  t.after(() => browser.close());
  const page=await browser.newPage({viewport:{width:1280,height:800},locale:"ja-JP"});
  t.after(() => page.close());
  let booted=false;
  async function scenario(name, run) {
    await t.test(name, async () => {
      if (!booted) { await page.goto(baseUrl); booted=true; }
      await run(page);
    });
  }
  await scenario("human last: preview, cancel, old IDs and actual paid feeding/breeding", async page => {
    const initial=await load(page,fixtures.human);
    const exact=await save(page);
    await openWork(page,"meeting_place");
    assert.deepEqual(await click(page,"#actionPreview","/api/preview"),{legal:true});
    assert.deepEqual(committed(await state(page)),committed(initial));
    const first=await submit(page,"/api/play");
    const obsolete=offer(first);
    assert.deepEqual(committed(first),committed(initial));
    assert.equal(await page.evaluate(() => document.querySelector("#quickSave").disabled),true);
    await reject(page,"/api/save",{});
    assert.deepEqual(committed(await click(page,"#cancelCubeCutter","/api/decision")),committed(initial));
    assert.equal(await save(page),exact);
    await openWork(page,"meeting_place");
    const second=await submit(page,"/api/play");
    assert.notEqual(offer(second),obsolete);
    await reject(page,"/api/decision",{cube_cutter:true,decision_id:obsolete,confirmed:true});
    await reject(page,"/api/decision",{cube_cutter:true,decision_id:second.cube_cutter_id,confirmed:true,cancel:true});
    const feeding=await click(page,"#acceptCubeCutter","/api/decision");
    assert.equal(feeding.harvest.phase,"feeding");
    assert.equal(feeding.harvest.preview.players[0].bonus_points,1);
    assert.equal(feeding.harvest.preview.players[0].supply.wood,initial.public.players[0].supply.wood-1);
    assert.deepEqual(committed(feeding),committed(initial));
    assert.equal(Object.hasOwn(feeding.harvest.preview,"hidden_round_deck"),false);
    const breeding=await step(page);
    assert.equal(breeding.harvest.phase,"breeding");
    await reject(page,"/api/harvest",{decision_id:feeding.harvest.decision_id,cube_cutter:true,feeding:{}});
    assert.deepEqual(committed(breeding),committed(initial));
    const staleBreedingId=breeding.harvest.decision_id;
    const undo=await click(page,"#cancelCubeCutter","/api/decision");
    assert.deepEqual(committed(undo),committed(initial));
    assert.equal(await save(page),exact);
    await openWork(page,"meeting_place");
    offer(await submit(page,"/api/play"));
    await click(page,"#acceptCubeCutter","/api/decision");
    await step(page);
    await reject(page,"/api/harvest",{decision_id:staleBreedingId,cube_cutter:true,breeding:{births:[]}});
    const done=await step(page);
    assert.equal(done.public.round,5);
    assert.equal(done.public.players[0].bonus_points,1);
    const g=await roundTrip(page,done);
    const burns=g.log.events.filter(e=>e.kind==="pending_resolution"&&
      JSON.stringify(e.payload).includes("harvest_bonus_and_refresh_plans"));
    assert.equal(burns.length,1);
  });
  await scenario("three players: registry card, explicit decline and one final feeding", async page => {
    const initial=await load(page,fixtures.three_players);
    assert.equal(initial.public.players.length,3);
    const same=await save(page);
    assert.equal(JSON.parse(same).game.card_set.definitions.filter(c=>c.id==="C098").length,1);
    await openWork(page,"meeting_place");
    offer(await submit(page,"/api/play"));
    const feeding=await click(page,"#declineCubeCutter","/api/decision");
    assert.deepEqual(committed(feeding),committed(initial));
    assert.equal(feeding.harvest.preview.players[0].supply.wood,initial.public.players[0].supply.wood);
    await step(page);
    const done=await step(page);
    for (const player of done.public.players) {
      assert.equal(player.bonus_points ?? 0,0);
      assert.equal(player.feeding_phases_completed,1);
    }
    await roundTrip(page,done);
  });
  for (const [tag,cooker,accept,wantAfter,wantFinal] of [
    ["cpu_last_cooker",true,true,1,1],
    ["cpu_last_cooker",true,false,2,3],
    ["cpu_last_no_cooker",false,true,2,3],
  ]) {
    await scenario("CPU last, owner's choice="+accept+", Fireplace="+cooker, async page => {
      const fixture=fixtures[tag];
      await load(page,fixture.before);
      await openWork(page,"day_laborer");
      const original=await submit(page,"/api/play");
      assert.equal(original.public.active_player,1);
      // The legacy fixture includes the retired hand count mirror. Keep the
      // actual response untouched so reintroducing that field fails the test.
      const expectedPublic=JSON.parse(fixture.at_offer).game.public;
      for (const player of expectedPublic.players) delete player.hand_size;
      assert.deepEqual(original.public,expectedPublic);
      const prior=offer(original);
      let feeding=await click(page,accept?"#acceptCubeCutter":"#declineCubeCutter","/api/decision");
      assert.equal(feeding.harvest.preview.players[0].supply.food,accept?3:4);
      if(cooker&&accept) {
        const again=await click(page,"#cancelCubeCutter","/api/decision");
        assert.notEqual(offer(again),prior);
        assert.deepEqual(committed(again),committed(original));
        await reject(page,"/api/decision",{cube_cutter:true,decision_id:prior,confirmed:true});
        feeding=await click(page,"#acceptCubeCutter","/api/decision");
      }
      assert.deepEqual(committed(feeding),committed(original));
      const breeding=await step(page);
      const p=breeding.harvest.preview.players[0];
      assert.equal(sheep(p),wantAfter);
      assert.equal(p.begging,accept&&!cooker?1:0);
      assert.deepEqual(committed(breeding),committed(original));
      const final=await step(page,wantAfter===2?p.pastures[0].id:undefined);
      assert.equal(sheep(final.public.players[0]),wantFinal);
      assert.equal(final.public.players[0].bonus_points ?? 0,Number(accept));
      await roundTrip(page,final);
    });
  }
  await scenario("CPU's own C098 offer keeps the legacy decline", async page => {
    await load(page,fixtures.cpu_owner);
    await openWork(page,"meeting_place");
    const queued=await submit(page,"/api/play");
    assert.equal(queued.decision,null);
    assert.equal(queued.harvest.phase,"feeding");
    assert.equal(queued.cube_cutter_id,undefined);
    // A stale Cube Cutter form cannot be applied to an unrelated harvest.
    await reject(page,"/api/harvest",{
      cube_cutter:true,decision_id:1,feeding:{
        preserve_pairs_first:true,
        priorities:["stored_food","joinery","pottery","basketry","vegetables","grain","sheep","boar","cattle"],
      },
    });
    await step(page);
    const done=await step(page);
    assert.equal(done.public.players[1].bonus_points ?? 0,0);
    const g=await roundTrip(page,done);
    assert.equal(g.log.events.filter(e=>e.player===1 && e.kind==="pending_resolution" &&
      JSON.stringify(e.payload).includes("harvest_decision_window")).length,1);
  });
  for (const wood of [false,true]) {
    await scenario("A149 before C098, B145 wood tender="+wood, async page => {
      const original=await load(page,fixtures[wood?"b145":"a149"]);
      await openWork(page,"traveling_players");
      const room=await submit(page,"/api/play");
      assert.equal(room.decision.type,"build_rooms");
      assert.equal(room.decision.source_card,"A149");
      assert.deepEqual(committed(room),committed(original));
      await clickButton(page,"塗装美術家：部屋を建てる");
      if(wood) await choose(page,"#artistTender","wood");
      await clickInPage(page,'[data-site="1"]');
      offer(await submit(page,"/api/decision"));
      const feeding=await click(page,"#acceptCubeCutter","/api/decision");
      assert.equal(feeding.harvest.preview.players[0].farm[1].tile,"Room");
      assert.equal(feeding.harvest.preview.players[0].supply.wood,original.public.players[0].supply.wood-6-Number(wood));
      assert.equal(feeding.harvest.preview.players[0].supply.reed,original.public.players[0].supply.reed-Number(!wood));
      assert.deepEqual(committed(feeding),committed(original));
      await step(page);
      const done=await step(page);
      assert.equal(done.public.players[0].farm[1].tile,"Room");
      assert.equal(done.public.players[0].bonus_points,1);
      await roundTrip(page,done);
    });
  }
  for (const [tag,card] of [["dwelling","D002"],["furrows","D003"]]) {
    await scenario(card+" resolves before C098, with one left pass", async page => {
      const original=await load(page,fixtures[tag]);
      await openWork(page,"meeting_place",card);
      const earlier=await submit(page,"/api/play");
      if(card==="D002") {
        assert.equal(earlier.decision.type,"dwelling_plan_renovation");
        // The same numeric ID in another kind of dialog cannot grant it.
        await reject(page,"/api/decision",{
          cube_cutter:true,decision_id:earlier.decision.decision_id,confirmed:true,
        });
        await clickInPage(page,"#dwellingPlanDecision");
        await choose(page,"#dwellingPlanChoice","renovate");
      } else {
        assert.equal(earlier.decision.type,"furrows_sow");
        await clickInPage(page,"#furrowsDecision");
        const index=earlier.decision.options.findIndex(o=>o.cell===10 && o.crop==="grain");
        assert.ok(index>=0);
        await choose(page,"#furrowsPlant",String(index));
      }
      const next=await submit(page,"/api/decision");
      offer(next);
      assert.deepEqual(committed(next),committed(original));
      const feeding=await click(page,"#declineCubeCutter","/api/decision");
      if(card==="D002") assert.equal(feeding.harvest.preview.players[0].house,"clay");
      else assert.equal(feeding.harvest.preview.players[0].farm[10].tile.Field.remaining,2);
      await step(page);
      const done=await step(page);
      const g=await roundTrip(page,done);
      assert.equal(g.cards.hands[0].includes(card),false);
      assert.equal(g.cards.hands[1].filter(c=>c===card).length,1);
    });
  }
});
