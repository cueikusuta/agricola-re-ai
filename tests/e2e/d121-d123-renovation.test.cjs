"use strict";
const assert=require("node:assert/strict");
const {test}=require("node:test");
const {connectBrowser}=require("./support/browser.cjs");
const {BASE,advanceUntil,apiFor,dealWithCards,finishHarvestApi,idleAction,
  owner,setupOccupation,state}=require("./support/card-batch1.cjs");
const url=route=>new URL(route,BASE).href;
const actor=v=>(v.harvest?.preview??v.public).players[0];
const neighbours=cell=>[cell%5>0?cell-1:null,cell%5<4?cell+1:null,cell>=5?cell-5:null,cell<10?cell+5:null]
  .filter(cell=>cell!==null);
// Two room cells in build order for one Farm Expansion action: the first is
// already legal, the second borders it and becomes legal once it is built.
function roomPair(cells,farm){
  for(const first of cells){
    for(const second of neighbours(first)){
      if(farm[second].tile==="Empty"&&!farm[second].stable)return[first,second];
    }
  }
  return [];
}
const IDLE=["day_laborer","fishing","traveling_players","meeting_place"];
const uiTime={total:0,parts:{}};
const timed=async(name,fn)=>{const t0=Date.now();try{return await fn();}finally{const ms=Date.now()-t0;uiTime.total+=ms;uiTime.parts[name]=(uiTime.parts[name]??0)+ms;}};

async function show(page,view){
  await page.evaluate(next=>{
    const editor=document.querySelector("#editor");
    if(editor&&editor.open)editor.close();
    state=next;
    busy=false;
    selectedSpace=null;
    mode=null;
    actionPage=0;
    render();
  },view);
}

async function uiPlay(page,view,space,fields={},readTenders=false){
  const waiting=page.waitForResponse(response=>
    new URL(response.url()).pathname==="/api/play"&&response.request().method()==="POST");
  const inspected=await page.waitForFunction(([view,space,fields,readTenders])=>{
    const editor=document.querySelector("#editor");
    if(editor&&editor.open)editor.close();
    state=view;
    busy=false;
    selectedSpace=null;
    mode=null;
    actionPage=0;
    render();
    if(!document.querySelector("#editor")?.open){
      const tile=document.querySelector(`#actions button[data-space="${space}"]`);
      if(!tile){
        const next=[...document.querySelectorAll("#actionNav button")]
          .find(button=>button.textContent.trim()==="次へ");
        if(!next||next.disabled)throw new Error(`${space} is not offered`);
        next.click();
        return false;
      }
      if(tile.disabled)return false;
      tile.scrollIntoView({block:"center",inline:"center"});
      tile.click();
      return false;
    }
    for(const [selector,value] of Object.entries(fields)){
      const control=document.querySelector(selector);
      if(!control||control.disabled)return false;
      control.value=value;
      control.dispatchEvent(new Event("input",{bubbles:true}));
      control.dispatchEvent(new Event("change",{bubbles:true}));
    }
    const options=readTenders
      ?[...document.querySelectorAll("#renovationTender option")].map(option=>option.textContent)
      :null;
    const confirm=document.querySelector("#confirm");
    if(!confirm||confirm.disabled)return false;
    confirm.click();
    return {options};
  },[view,space,fields,readTenders]);
  const response=await waiting;
  const text=await response.text();
  assert.ok(response.ok(),`${space}: ${text.slice(0,500)}`);
  const payload=response.request().postDataJSON();
  const played=JSON.parse(text);
  await page.waitForFunction(()=>!busy);
  return {view:played,payload,options:inspected.options};
}

async function scenario(page,errors,id,gains={wood:15,clay:15,reed:10,food:30}){
  errors.length=0;
  const api=apiFor(page),setup="E2E_SETUP_"+id;
  const support=setupOccupation(setup,gains);
  let view=(await dealWithCards(api,{players:2,cardIds:[id,setup],overrides:{[setup]:support}})).view;
  const quiet=(avoid=[])=>v=>idleAction(v,[...IDLE,...avoid]);
  async function reach(space,avoid=[]){
    view=await advanceUntil(api,view,v=>!v.harvest&&!v.decision&&v.legal.includes(space),quiet(avoid));
  }
  async function occ(card){
    await reach("lessons");
    view=(await timed("play",()=>uiPlay(page,view,"lessons",{"#occupation":card}))).view;
    assert.ok(actor(view).played_cards.includes(card));
    view=await finishHarvestApi(api,view);
  }
  async function replay(){
    const raw=(await api("/api/save",{})).save_text;
    const saved=JSON.parse(raw);
    const response=await page.request.post(url("/api/load"),{headers:{"content-type":"application/json"},data:raw});
    const text=await response.text();
    assert.ok(response.ok(),text);
    const loaded=JSON.parse(text);
    assert.deepEqual(loaded.public,view.public);
    const again=JSON.parse((await api("/api/save",{})).save_text);
    assert.deepEqual(again.game.public,saved.game.public);
    assert.equal(again.game.log.integrity_hash,saved.game.log.integrity_hash);
    await timed("show",()=>show(page,loaded));
    assert.deepEqual((await timed("state",()=>state(page))).public,view.public);
  }
  // Renovation prices reach the owner as `detail_hints[space].renovation_payments`
  // (the tender list the editor prints); the engine's own quote must match the
  // printed price and the payment it settles.
  function checkRenovationQuote(target,quote){
    const quotes=view.detail_hints?.house_redevelopment?.renovation_payments;
    assert.ok(Array.isArray(quotes)&&quotes.length,"the renovation offers tenders");
    const entry=quotes.find(entry=>entry.target===target);
    assert.ok(entry,"a "+target+" renovation is offered");
    const price=entry.ordinary;
    assert.ok(price,"the ordinary "+target+" payment is affordable");
    assert.deepEqual([price.material,price.amount,price.reed],
      [quote.material,quote.amount,quote.reed],"the "+target+" renovation quote");
  }
  function checkSupply(actual,prior,deltas,context){
    for(const [good,delta] of Object.entries(deltas)){
      assert.equal(actual[good],prior[good]+delta,good+" paid for "+context);
    }
  }
  async function renovateTo({from,house,target="clay",deltas,label,quote}){
    await reach("house_redevelopment");
    const before=owner(view);
    const prior={...before.supply};
    assert.equal(String(before.house).toLowerCase(),from);
    if(quote)checkRenovationQuote(target,quote);
    const result=await timed("post",()=>uiPlay(page,view,"house_redevelopment",{"#buy":""},Boolean(label)));
    if(label){
      assert.ok(result.options.includes(label),"renovation tender shows "+label+": "+result.options.join("|"));
    }
    assert.equal(result.payload.space,"house_redevelopment");
    const p=actor(result.view);
    assert.equal(String(p.house).toLowerCase(),house);
    checkSupply(p.supply,prior,deltas,"the renovation");
    view=await finishHarvestApi(api,result.view);await replay();
  }
  // `rooms`/`stables` are counts; the sites come from the engine's own legal
  // cells for the Farm Expansion the owner is about to take.
  async function buildBundle(counts,deltas){
    await reach("farm_expansion");
    const before=owner(view);
    const prior={...before.supply};
    const roomCells=view.detail_hints.farm_expansion.room_cells;
    const rooms=counts.rooms===2
      ?roomPair(roomCells,view.public.players[0].farm)
      :roomCells.slice(0,counts.rooms);
    const stableCells=view.detail_hints.farm_expansion.stable_cells
      .filter(cell=>!rooms.includes(cell)).slice(0,counts.stables);
    assert.equal(rooms.length,counts.rooms,"enough legal room cells: "+roomCells.join(","));
    assert.equal(stableCells.length,counts.stables,"enough legal stable cells");
    const fields={};
    if(rooms.length)fields["#rooms"]=rooms.join(",");
    if(stableCells.length)fields["#stables"]=stableCells.join(",");
    const result=await timed("post",()=>uiPlay(page,view,"farm_expansion",fields));
    assert.equal(result.payload.space,"farm_expansion");
    const p=actor(result.view);
    checkSupply(p.supply,prior,deltas,"the build");
    for(const cell of rooms)assert.equal(p.farm[cell].tile,"Room");
    for(const cell of stableCells)assert.equal(p.farm[cell].stable,true);
    view=await finishHarvestApi(api,result.view);await replay();
  }
  await occ(setup);await occ(id);
  return{renovateTo,buildBundle,reach,api,page,occ,replay,
    get view(){return view;},set view(next){view=next;},get errors(){return errors;}};
}

test("D121/D123 renovation scenarios",{timeout:1500000},async t=>{
  const chrome=process.env.AGRICOLA_CHROME_BIN;
  const browser=await connectBrowser({...(chrome?{executablePath:chrome}:{channel:"chrome"}),headless:true});
  t.after(()=>browser.close());
  const page=await browser.newPage({locale:"ja-JP",viewport:{width:1280,height:850}});
  const errors=[];
  page.on("pageerror",error=>errors.push(error.message));
  await timed("goto",async()=>{await page.goto(BASE);await page.waitForFunction(()=>!!state&&!busy);});

  await t.test("D121 Clay Plasterer: one-clay renovation and three-clay rooms with canonical replay",
    {timeout:480000},async t=>{
    const ctx=await scenario(page,errors,"D121",{wood:20,clay:20,reed:12,stone:10,food:30});
    // Control: D121 is in play, yet a wooden room keeps the printed price
    // (5 wood + 2 reed) instead of the clay bundle.
    await ctx.buildBundle({rooms:1,stables:0},{wood:-5,reed:-2});
    // Wooden house -> clay: exactly 1 clay + 1 reed for any room count, and the
    // tender the editor prints is the same price the engine settles.
    await ctx.renovateTo({from:"wood",house:"clay",deltas:{clay:-1,reed:-1},
      label:"通常：粘土1＋葦1",quote:{material:"clay",amount:1,reed:1}});
    // Two clay rooms in one action pay the bundle per room: 6 clay + 4 reed.
    await ctx.buildBundle({rooms:2,stables:0},{clay:-6,reed:-4});
    // A room and a stable in the same action keep independent prices: the room
    // pays 3 clay + 2 reed, the stable its printed 2 wood.
    await ctx.buildBundle({rooms:1,stables:1},{clay:-3,reed:-2,wood:-2});
    // Clay -> stone stays untouched by D121: one stone per room plus 1 reed.
    const rooms=ctx.view.public.players[0].farm.filter(cell=>cell.tile==="Room").length;
    assert.equal(rooms,6,"three build actions added four rooms to the starting two");
    await ctx.renovateTo({from:"clay",house:"stone",target:"stone",deltas:{stone:-rooms,reed:-1},
      label:"通常：石"+rooms+"＋葦1",quote:{material:"stone",amount:rooms,reed:1}});
    t.diagnostic("UI_TIMING D121 "+JSON.stringify(uiTime));
    assert.deepEqual(ctx.errors,[]);
  });

  await t.test("D121 Clay Plasterer: one clay without a reed is refused, one reed from the board is enough",
    {timeout:300000},async t=>{
    // The owner starts with no clay and no reed, so the board supplies both.
    const ctx=await scenario(page,errors,"D121",{wood:5,clay:0,reed:0,food:30});
    const {api}=ctx;
    // Never take the reed bank while waiting, so the reed stays at zero.
    const noReed=v=>idleAction(v,["reed_bank"]);
    let view=await advanceUntil(api,ctx.view,
      v=>!v.harvest&&!v.decision&&v.public.active_player===0
        &&(v.public.revealed||[]).includes("house_redevelopment")
        &&v.public.players[0].supply.clay>=1,noReed,400);
    const held=view.public.players[0].supply;
    assert.equal(held.reed,0,"the owner still holds no reed");
    assert.ok(held.clay>=1,"the owner holds the single clay D121 asks for");
    assert.ok(!view.legal.includes("house_redevelopment"),
      "D121's 1 clay + 1 reed renovation is illegal without the reed");
    const before=await api("/api/save",{});
    const refused=await page.request.post(url("/api/play"),
      {data:{space:"house_redevelopment",detail:{Renovate:{bonus_improvement:null,instant_bake:0,pastures:[]}}}});
    assert.equal(refused.ok(),false,"the engine refuses the unaffordable renovation");
    assert.equal((await api("/api/save",{})).save_text,before.save_text,"the refusal changes nothing");
    // Reed Bank is an ordinary board space: take one reed, then renovate.
    view=await advanceUntil(api,view,
      v=>!v.harvest&&!v.decision&&v.public.active_player===0&&v.legal.includes("reed_bank"),noReed,400);
    const gained=(await timed("place",()=>uiPlay(page,view,"reed_bank"))).view;
    assert.ok(gained.public.players[0].supply.reed>0,"the reed bank supplies the missing reed");
    ctx.view=gained;
    const ready=await advanceUntil(api,gained,
      v=>!v.harvest&&!v.decision&&v.legal.includes("house_redevelopment"),noReed,400);
    assert.ok(ready.public.players[0].supply.clay>=1,"the owner still holds clay");
    ctx.view=ready;
    // Renovating now pays exactly 1 clay + 1 reed out of whatever is held.
    await ctx.renovateTo({from:"wood",house:"clay",deltas:{clay:-1,reed:-1}});
    t.diagnostic("UI_TIMING D121 "+JSON.stringify(uiTime));
    assert.deepEqual(ctx.errors,[]);
  });

  await t.test("D123 Renovation Preparer: actual wood room +2 clay, clay room +2 stone and replay",
    {timeout:360000},async t=>{
    const ctx=await scenario(page,errors,"D123");
    await ctx.buildBundle({rooms:1,stables:0},{wood:-5,reed:-2,clay:2});
    await ctx.renovateTo({from:"wood",house:"clay",target:"clay",deltas:{clay:-3,reed:-1}});
    await ctx.buildBundle({rooms:1,stables:0},{clay:-5,reed:-2,stone:2});
    t.diagnostic("UI_TIMING D121 "+JSON.stringify(uiTime));
    assert.deepEqual(ctx.errors,[]);
  });
});
