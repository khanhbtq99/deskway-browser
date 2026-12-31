// Bài thử quyết định cử chỉ, chạy bằng Node không cần CEF.
// Chạy đúng script được nhúng vào renderer, dùng đồng hồ và DOM giả nhỏ.
'use strict';
const assert = require('node:assert/strict');
const vm = require('node:vm');
const fs = require('node:fs');
const path = require('node:path');
const code = fs.readFileSync(path.join(__dirname, '../assets/history-swipe.js'), 'utf8');
class Element {
  constructor({tag='div', editable=false, width=500, scrollWidth=width, overflow='visible', overscroll='auto'}={}) {
    Object.assign(this,{tag,isContentEditable:editable,clientWidth:width,scrollWidth,overflowX:overflow,overscrollBehaviorX:overscroll});
  }
  matches(selector) { return selector.split(',').includes(this.tag); }
}
function fixture() {
  const root=new Element({tag:'html'}), neutral=new Element();
  const events=new Map(), docEvents=new Map(), timers=new Map(), frames=new Map(), seen=[], indicators=[];
  let flags=7, reducedMotion=true;
  const makeNode=()=>({style:{setProperty(k,v){this[k]=v}},attrs:{},children:[],
    setAttribute(k,v){this.attrs[k]=v},append(...nodes){this.children.push(...nodes)},
    attachShadow(){return makeNode()},remove(){this.removed=true},
    animate(){return {finished:new Promise(()=>{})}}});
  root.append=host=>indicators.push(host);
  let n=0;
  const document={scrollingElement:root,documentElement:root,createElement:makeNode,visibilityState:'visible',addEventListener:(k,v)=>docEvents.set(k,v)};
  const location={href:'https://example.test/a'};
  vm.runInNewContext(code,{Element,document,location,Number,Math,
    send:(kind,value)=>kind==='history-swipe-state'?String(flags):seen.push([kind,value]),getComputedStyle:e=>e,
    requestAnimationFrame:fn=>{frames.set(++n,fn);return n},cancelAnimationFrame:id=>frames.delete(id),
    matchMedia:()=>({matches:reducedMotion}),
    addEventListener:(k,v)=>events.set(k,v),setTimeout:(fn,ms)=>{assert.equal(ms,130); timers.set(++n,fn);return n},
    clearTimeout:id=>timers.delete(id)});
  const fire=(dx,dy=0,props={})=>{
    const el=props.target||neutral;
    const e={isTrusted:true,deltaX:dx,deltaY:dy,deltaMode:0,ctrlKey:false,shiftKey:false,
      altKey:false,metaKey:false,buttons:0,target:el,defaultPrevented:false,
      composedPath:()=>[el,root],...props};
    events.get('wheel')(e);return e;
  };
  const burst=(dx,dy=0,props={})=>{for(let i=0;i<8;i++)fire(dx,dy,props)};
  const finish=()=>{assert.ok(timers.size<=1);const fs=[...timers.values()];timers.clear();fs.forEach(f=>f())};
  const paint=()=>{const f=[...frames.values()];frames.clear();f.forEach(fn=>fn())};
  const setFlags=v=>flags=v, setReducedMotion=v=>reducedMotion=v;
  return {root,neutral,events,docEvents,document,location,fire,burst,finish,seen,timers,paint,indicators,setFlags,setReducedMotion,frames};
}
let total=0;
function check(name, run, expected=[]) {
  const f=fixture();run(f);f.finish();assert.deepEqual(f.seen,expected,name);assert.equal(f.timers.size,0);assert.equal(f.frames.size,0);assert.ok(f.indicators.every(x=>x.removed));total++;console.log('OK',name);
}
const back=[['history-swipe','back']],forward=[['history-swipe','forward']];
check('negative trackpad motion = back',f=>f.burst(-24),back);
check('positive trackpad motion = forward',f=>f.burst(24),forward);
check('short coalesced DirectManipulation-like burst',f=>{f.fire(-45,8);f.fire(-44,9)},back);
check('slanted but horizontal-dominant swipe with vertical tail',f=>{f.fire(-22,9);f.fire(-31,13);f.fire(-35,10);f.fire(0,7)},back);
check('subthreshold movement stays on page',f=>{f.fire(-41);f.fire(-40)});
check('two coarse mouse notches do not navigate',f=>{f.fire(-120);f.fire(-120)});
check('small reverse noise is tolerated',f=>{f.fire(-45);f.fire(3);f.fire(-47)},back);
check('vertical after dominant swipe cancels',f=>{f.fire(-55);f.fire(-50);f.fire(0,26)});
check('disabled locally, no gesture timer',f=>{f.setFlags(0);f.burst(-25);assert.equal(f.timers.size,0)});
check('disabled mid gesture no navigation',f=>{f.burst(-25);f.setFlags(0)});
check('trace short gesture has only numeric summary',f=>{f.setFlags(15);f.fire(-23,4);f.fire(-25,3)},[['history-swipe-trace','short,2,2,-48,7']]);
check('trace records coalesced commit',f=>{f.setFlags(15);f.fire(-45,8);f.fire(-44,9)},[['history-swipe-trace','commit,2,2,-89,17'],...back]);
check('trace records blocked reason',f=>{f.setFlags(15);f.burst(-24,0,{target:new Element({width:100,scrollWidth:700,overflow:'auto'})})},[['history-swipe-trace','scrollable,8,8,-192,0']]);
check('trace off: no diagnostic IPC',f=>f.burst(-24),back);
check('indicator tracks progress, disappears on commit',f=>{
  f.fire(-19);f.paint();assert.equal(f.indicators.length,1);const host=f.indicators[0];
  const first=host.style.transform;assert.equal(host.attrs['aria-hidden'],'true');assert.ok(host.inert);
  f.fire(-45);f.paint();assert.notEqual(host.style.transform,first);assert.equal(host.style.filter,'none');
  f.fire(-28);f.paint();assert.equal(host.style.filter,'brightness(1.22)');
},back);
check('pagehide tears down a fading indicator before BFCache',f=>{
  f.setReducedMotion(false);f.burst(-25);f.paint();f.finish();
  assert.equal(f.indicators.length,1);assert.ok(!f.indicators[0].removed);
  f.events.get('pagehide')();assert.ok(f.indicators[0].removed)
},back);
check('indicator removed on cancelled gesture',f=>{f.fire(-25);f.paint();assert.equal(f.indicators.length,1);f.events.get('pointerdown')();assert.ok(f.indicators[0].removed)});
check('no indicator when no history',f=>{f.setFlags(1);f.burst(-25);f.paint();assert.equal(f.indicators.length,0)},back);
check('no indicator for horizontal scrollable region',f=>{f.burst(-25,0,{target:new Element({width:100,scrollWidth:700,overflow:'auto'})});f.paint();assert.equal(f.indicators.length,0)});
check('no indicator for site-claimed event',f=>{f.fire(-25).defaultPrevented=true;f.paint();assert.equal(f.indicators.length,0)});
check('hidden root overflow is not a user scroll region',f=>{f.root.scrollWidth=900;f.root.overflowX='hidden';f.burst(-24)},back);
check('vertical wheel fast path',f=>{f.burst(0,40);assert.equal(f.timers.size,0)});
check('diagonal scroll',f=>f.burst(30,20));
check('line-mode wheel',f=>f.burst(-25,0,{deltaMode:1}));
check('modified mouse wheel',f=>f.burst(-25,0,{shiftKey:true}));
check('pinch gesture',f=>f.burst(-25,0,{ctrlKey:true}));
check('synthetic dispatch cannot navigate',f=>f.burst(-30,0,{isTrusted:false}));
check('momentum alone cannot navigate on new page',f=>f.burst(-30,0,{momentum:true}));
check('zero-delta end does not cancel',f=>{f.burst(-25);f.fire(0,0)},back);
check('single large mouse wheel cannot navigate',f=>f.fire(-220));
check('repeated coarse mouse wheel cannot navigate',f=>f.burst(-120));
check('small distance cannot navigate',f=>f.burst(-6));
check('reversed movement cancels',f=>{f.burst(-24);f.fire(25)});
check('vertical interruption cancels',f=>{f.burst(-24);f.fire(0,40)});
check('nested scrollable carousel at edge',f=>f.burst(-24,0,{target:new Element({width:100,scrollWidth:700,overflow:'auto'})}));
check('wide root page',f=>{f.root.scrollWidth=900;f.burst(-24)});
check('overscroll contain',f=>{f.root.overscrollBehaviorX='contain';f.burst(-24)});
check('canvas / custom map',f=>f.burst(-24,0,{target:new Element({tag:'canvas'})}));
check('input control',f=>f.burst(-24,0,{target:new Element({tag:'input'})}));
check('contenteditable',f=>f.burst(-24,0,{target:new Element({editable:true})}));
check('site claims earlier event',f=>{const e=f.fire(-25);e.defaultPrevented=true;f.burst(-25)});
check('site claims last event',f=>{f.burst(-25);f.fire(-25).defaultPrevented=true});
check('navigation before idle cancels',f=>{f.burst(-25);f.location.href='https://example.test/b'});
check('tab hidden cancels',f=>{f.burst(-25);f.document.visibilityState='hidden';f.docEvents.get('visibilitychange')()});
check('window focus lost cancels',f=>{f.burst(-25);f.events.get('blur')()});
check('user clicks cancels',f=>{f.burst(-25);f.events.get('pointerdown')()});
check('one action for long single burst',f=>{for(let i=0;i<200;i++)f.fire(-20);assert.equal(f.timers.size,1)},back);
console.log(total+' history swipe tests passed');
