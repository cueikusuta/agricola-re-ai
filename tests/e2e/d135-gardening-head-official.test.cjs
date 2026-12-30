"use strict";
const assert=require("node:assert/strict");
const {test}=require("node:test");
const {chromium}=require("playwright-core");
const {BASE,advanceUntil,apiFor,dealWithCards,finishHarvestApi,idleAction,
  owner,openSpace,playOccupationWithUi,reload,setupOccupation,state,uiPost}=require("./support/card-batch1.cjs");
const id="D135", setup="E2E_SETUP_D135";
const url=route=>new URL(route,BASE).href;
const actor=v=>(v.harvest?.preview??v.public).players[0];
const vegFields=p=>p.farm.reduce((n,c)=>n+(c.tile?.Field?.crop==="vegetable"?c.tile.Field.remaining:0),0);

test("D135 Gardening Head Official: actual unstarted-round wood tiers and all-player field-vegetable scoring",{
  timeout:360000,
},async t=>{
  const chrome=process.env.AGRICOLA_CHROME_BIN;
  const browser=await chromium.launch({...(chrome?{executablePath:chrome}:{channel:"chrome"}),headless:true});
  t.after(()=>browser.close());
  const page=await browser.newPage({locale:"ja-JP",viewport:{width:1280,height:850}});
  const errors=[];
  page.on("pageerror",error=>errors.push(error.message));
  await page.goto(BASE);
  await page.waitForFunction(()=>!!state&&!busy);
  const api=apiFor(page);
  const support=setupOccupation(setup,{vegetable:2,food:30});
  let view=(await dealWithCards(api,{players:3,cardIds:[id,setup],overrides:{[setup]:support}})).view;
  async function reach(space,minRound=1){
    view=await advanceUntil(api,view,v=>!v.harvest&&!v.decision&&v.public.round>=minRound&&v.legal.includes(space),idleAction);
  }
  // The setup card is actually dealt and played; its vegetables stay loose
  // until legitimate sowing. No farm, round, score or supply setter.
  await reach("lessons");
  await reload(page);
  view=(await playOccupationWithUi(page,setup)).view;
  view=await finishHarvestApi(api,view);
  async function load(raw){
    const response=await page.request.post(url("/api/load"),{headers:{"content-type":"application/json"},data:raw});
    assert.ok(response.ok(),await response.text());
    view=await response.json();
    await reload(page);
    assert.deepEqual((await state(page)).public,view.public);
  }
  async function replay(){
    const raw=(await api("/api/save",{})).save_text;
    const saved=JSON.parse(raw);
    const before=view.public;
    await load(raw);
    assert.deepEqual(view.public,before);
    const again=JSON.parse((await api("/api/save",{})).save_text);
    assert.deepEqual(again.game.public,saved.game.public);
    assert.equal(again.game.log.integrity_hash,saved.game.log.integrity_hash);
    return raw;
  }
  function score(){
    const counts=view.public.players.map(vegFields);
    const max=Math.max(...counts);
    for(let seat=0;seat<counts.length;seat++)
      assert.equal(view.standings.scores[seat].categories.card_bonus,counts[seat]===max?2:0,
        "all players tied for most field vegetables gain two; loose crops ignored");
  }

  // Canonical branches only: evaluate each printed exact threshold once.
  let early;
  for(const [round,wood] of [[5,4],[8,3],[11,2],[12,0]]){
    await reach("lessons",round);
    // A later round cannot masquerade as the exact printed boundary.
    assert.equal(view.public.round,round);
    assert.ok(view.hand.includes(id));
    const baseline=(await api("/api/save",{})).save_text;
    const before=owner(view).supply.wood;
    await reload(page);
    view=(await playOccupationWithUi(page,id)).view;
    assert.ok(actor(view).played_cards.includes(id));
    assert.equal(actor(view).supply.wood,before+wood);
    view=await finishHarvestApi(api,view);
    const saved=await replay();
    score();
    if(round===5){
      assert.ok(owner(view).supply.vegetable>0);
      assert.equal(vegFields(owner(view)),0,"loose vegetables are not field vegetables");
      early=saved;
    }
    await load(baseline);
  }
  // Resume the early, positively played game and sow at the last harvest.
  assert.ok(early);
  await load(early);
  await reach("farmland");
  const cell=view.detail_hints.farmland.plow_cells[0];
  assert.ok(Number.isInteger(cell));
  await reload(page);
  await openSpace(page,"farmland");
  await page.locator("#cell").fill(String(cell));
  view=(await uiPost(page,"/api/play",()=>page.locator("#confirm").click())).view;
  assert.ok(actor(view).farm[cell].tile.Field);
  view=await finishHarvestApi(api,view);
  view=await advanceUntil(api,view,v=>!v.harvest&&!v.decision&&v.public.round>=14&&
    v.legal.includes("grain_utilization")&&owner(v).supply.vegetable>0,idleAction);
  assert.equal(view.public.round,14);
  await reload(page);
  await openSpace(page,"grain_utilization");
  await page.locator("#plants").fill(cell+":vegetable");
  const planted=await uiPost(page,"/api/play",()=>page.locator("#confirm").click());
  assert.equal(actor(planted.view).farm[cell].tile.Field.crop,"vegetable");
  view=planted.view;
  for(let n=0;n<20&&!view.public.finished;n++){
    if(view.harvest){view=await finishHarvestApi(api,view);continue;}
    const next=idleAction(view);
    assert.ok(next);
    view=await api("/api/play",{space:next[0],detail:next[1]});
  }
  assert.equal(view.public.finished,true);
  assert.ok(vegFields(owner(view))>0,"real field vegetables survive final harvest");
  score();
  const end=view.standings;
  await replay();
  assert.deepEqual(view.standings,end);
  score();
  assert.deepEqual(errors,[]);
});
