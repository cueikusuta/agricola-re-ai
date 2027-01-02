"use strict";
const assert=require("node:assert/strict");
const {test}=require("node:test");
const {connectBrowser} = require("./support/browser.cjs");
const {BASE,advanceUntil,apiFor,dealWithCards,finishHarvestApi,idleAction,
  owner,openSpace,playOccupationWithUi,reload,setupOccupation,state,uiPost}=require("./support/card-batch1.cjs");
const id="D136",setup="E2E_SETUP_D136";
const url=route=>new URL(route,BASE).href;
const actor=v=>(v.harvest?.preview??v.public).players[0];
const fenced=p=>p.farm.filter(c=>c.stable&&c.tile?.Pasture).length;

test("D136 Animal Activist: actual wood thresholds and fenced-vs-unfenced stable scoring",{
  timeout:360000,
},async t=>{
  const chrome=process.env.AGRICOLA_CHROME_BIN;
  const browser=await connectBrowser();
  t.after(()=>browser.close());
  const page=await browser.newPage({locale:"ja-JP",viewport:{width:1280,height:850}});
  const errors=[];page.on("pageerror",error=>errors.push(error.message));
  await page.goto(BASE);await page.waitForFunction(()=>!!state&&!busy);
  const probe={t0:Date.now(),api:0,reload:0,ui:0,load:0,state:0,eval:0,waitFn:0,open:0};
  const rawEval=page.evaluate.bind(page);
  page.evaluate=async(...a)=>{const s=Date.now();try{return await rawEval(...a);}finally{probe.eval+=Date.now()-s;}};
  const rawWaitFn=page.waitForFunction.bind(page);
  page.waitForFunction=async(...a)=>{const s=Date.now();try{return await rawWaitFn(...a);}finally{probe.waitFn+=Date.now()-s;}};
  const rawApi=apiFor(page);
  const api=async(...a)=>{const s=Date.now();try{return await rawApi(...a);}finally{probe.api+=Date.now()-s;}};
  const reloadPage=async p=>{const s=Date.now();try{return await reload(p);}finally{probe.reload+=Date.now()-s;}};
  const playUi=async(...a)=>{const s=Date.now();try{return await playOccupationWithUi(...a);}finally{probe.ui+=Date.now()-s;}};
  const openSpaceP=async(...a)=>{const s=Date.now();try{return await openSpace(...a);}finally{probe.open+=Date.now()-s;}};
  const stateP=async p=>{const s=Date.now();try{return await state(p);}finally{probe.state+=Date.now()-s;}};
  const uiPostP=async(...a)=>{const s=Date.now();try{return await uiPost(...a);}finally{probe.ui+=Date.now()-s;}};
  const support=setupOccupation(setup,{wood:20,food:30});
  let view=(await dealWithCards(api,{players:3,cardIds:[id,setup],overrides:{[setup]:support}})).view;
  async function reach(space,minRound=1){
    view=await advanceUntil(api,view,v=>!v.harvest&&!v.decision&&v.public.round>=minRound&&v.legal.includes(space),idleAction);
  }
  await reach("lessons");
  await reloadPage(page);
  view=(await playUi(page,setup)).view;
  view=await finishHarvestApi(api,view);
  async function load(raw){
    const loadStart=Date.now();
    const response=await page.request.post(url("/api/load"),{headers:{"content-type":"application/json"},data:raw});
    assert.ok(response.ok(),await response.text());
    view=await response.json();probe.load+=Date.now()-loadStart;await reloadPage(page);
    assert.deepEqual((await stateP(page)).public,view.public);
  }
  async function replay(){
    const raw=(await api("/api/save",{})).save_text;
    const saved=JSON.parse(raw);const before=view.public;
    await load(raw);assert.deepEqual(view.public,before);
    const again=JSON.parse((await api("/api/save",{})).save_text);
    assert.deepEqual(again.game.public,saved.game.public);
    assert.equal(again.game.log.integrity_hash,saved.game.log.integrity_hash);
    return raw;
  }
  function score(){
    const counts=view.public.players.map(fenced);
    const max=Math.max(...counts);
    for(let seat=0;seat<counts.length;seat++)
      assert.equal(view.standings.scores[seat].categories.card_bonus,counts[seat]===max?2:0);
  }
  let early;
  for(const [round,wood] of [[5,4],[8,3],[11,2],[12,0]]){
    await reach("lessons",round);assert.equal(view.public.round,round);
    const baseline=(await api("/api/save",{})).save_text;
    const prior=owner(view).supply.wood;
    await reloadPage(page);
    view=(await playUi(page,id)).view;
    assert.ok(actor(view).played_cards.includes(id));
    assert.equal(actor(view).supply.wood,prior+wood);
    view=await finishHarvestApi(api,view);
    const saved=await replay();score();
    if(round===5)early=saved;
    await load(baseline);
  }
  assert.ok(early);await load(early);
  await reach("farm_expansion");
  const cell=view.detail_hints.farm_expansion.stable_cells[0];
  assert.ok(Number.isInteger(cell));
  await reloadPage(page);await openSpaceP(page,"farm_expansion");
  await page.locator("#stables").fill(String(cell));
  view=(await uiPostP(page,"/api/play",()=>page.locator("#confirm").click())).view;
  assert.equal(actor(view).farm[cell].stable,true);
  assert.equal(fenced(actor(view)),0,"a legal unfenced stable does not count");
  view=await finishHarvestApi(api,view);score();await replay();
  await reach("fencing");
  await reloadPage(page);await openSpaceP(page,"fencing");
  await page.locator("#pastures").fill(String(cell));
  view=(await uiPostP(page,"/api/play",()=>page.locator("#confirm").click())).view;
  assert.equal(actor(view).farm[cell].stable,true);
  assert.equal(fenced(actor(view)),1,"the actual fence makes that stable eligible");
  view=await finishHarvestApi(api,view);score();await replay();
  for(let i=0;i<150&&!view.public.finished;i++){
    if(view.harvest){view=await finishHarvestApi(api,view);continue;}
    const a=idleAction(view);assert.ok(a);
    view=await api("/api/play",{space:a[0],detail:a[1]});
  }
  assert.equal(view.public.finished,true);
  assert.equal(fenced(owner(view)),1);
  score();
  const final=view.standings;await replay();
  assert.deepEqual(view.standings,final);score();
  assert.deepEqual(errors,[]);
  console.log("PROBE D136",JSON.stringify({total:Date.now()-probe.t0,api:probe.api,reload:probe.reload,ui:probe.ui,load:probe.load,state:probe.state,eval:probe.eval,waitFn:probe.waitFn,open:probe.open,other:Date.now()-probe.t0-probe.api-probe.reload-probe.ui-probe.load-probe.state-probe.open}));
});
