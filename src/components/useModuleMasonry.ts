import {useLayoutEffect,useRef} from 'react';

export interface MasonryItem {height:number;fullWidth?:boolean}
export function moduleMasonry(width:number,minWidth:number,items:readonly MasonryItem[],gap=8,columnCount?:number){
 const capacity=Math.max(1,Math.floor((Math.max(0,width)+gap)/(Math.max(1,minWidth)+gap)));
 const columns=Math.max(1,Math.min(capacity,columnCount??capacity));
 const cardWidth=Math.max(0,(width-gap*(columns-1))/columns),bottom=Array(columns).fill(0) as number[];
 const boxes=items.map(item=>{
  if(item.fullWidth){const top=Math.max(...bottom);const end=top+item.height+gap;bottom.fill(end);return {left:0,top,width,height:item.height};}
  const top=Math.min(...bottom),column=bottom.indexOf(top);bottom[column]=top+item.height+gap;
  return {left:column*(cardWidth+gap),top,width:cardWidth,height:item.height};
 });
 return {columns,cardWidth,boxes,height:items.length?Math.max(0,...bottom)-gap:0};
}
/** Penalize extra columns unless they actually shorten the page. Tall cards
 * dominating every candidate must not create several nearly empty columns. */
export function chooseModuleColumns(candidates:readonly {columns:number;height:number}[]){
 let best=1,score=Infinity;
 for(const candidate of [...candidates].sort((a,b)=>a.columns-b.columns)){
  const next=candidate.height*(1+.35*(candidate.columns-1));
  if(next<score-.5){best=candidate.columns;score=next;}
 }
 return best;
}

/** Equal-width, height-aware placement. DOM and model order never change. */
export function useModuleMasonry(key:string){
 const ref=useRef<HTMLDivElement>(null);
 useLayoutEffect(()=>{
  const root=ref.current;if(!root)return;let queued=0,disposed=false;
  const cards=()=>Array.from(root.children).filter((el):el is HTMLElement=>el instanceof HTMLElement&&el.hasAttribute('data-module-card'));
  const layout=()=>{
   queued=0;if(disposed)return;const elements=cards(),width=root.clientWidth;if(!width)return;if(!elements.length){delete root.dataset.masonry;root.style.height='';return;}
   const minimum=Math.max(260,...elements.filter(el=>el.dataset.fullWidth!=='true').map(el=>Number(el.dataset.minWidth)||260));
   const capacity=Math.min(Math.max(1,elements.filter(el=>el.dataset.fullWidth!=='true').length),moduleMasonry(width,minimum,[]).columns);
   root.dataset.masonry='true';
   const measure=(columns:number)=>{
    const sizing=moduleMasonry(width,minimum,[],8,columns);
    for(const el of elements){const w=el.dataset.fullWidth==='true'?width:sizing.cardWidth;const css=`${w}px`;if(el.style.width!==css)el.style.width=css;}
    const items=elements.map(el=>({height:el.getBoundingClientRect().height,fullWidth:el.dataset.fullWidth==='true'}));
    const result=moduleMasonry(width,minimum,items,8,columns);
    // Full-width barriers occupy the same height in every candidate. They
    // should not bias the column count of the automatic cards towards one.
    const fixed=items.filter(item=>item.fullWidth).reduce((sum,item)=>sum+item.height+8,0);
    return {...result,balanceHeight:Math.max(0,result.height-fixed)};
   };
   // Measure at each real candidate width: fields can wrap inside wider cards,
   // so reusing heights measured for narrow columns gives the wrong answer.
   const candidates=[];
   for(let columns=1;columns<=capacity;columns++)candidates.push(measure(columns));
   const columns=chooseModuleColumns(candidates.map(c=>({columns:c.columns,height:c.balanceHeight})));
   const result=measure(columns);
   result.boxes.forEach((box,i)=>{const el=elements[i];el.style.left=`${box.left}px`;el.style.top=`${box.top}px`;});
   root.dataset.columns=String(columns);
   const height=`${result.height}px`;if(root.style.height!==height)root.style.height=height;
  };
  const schedule=()=>{if(!queued&&!disposed)queued=requestAnimationFrame(layout);};
  // ResizeObserver reports final geometry only; measuring intermediate widths
  // synchronously does not schedule a separate render for every candidate.
  const observer=new ResizeObserver(schedule);observer.observe(root);cards().forEach(el=>observer.observe(el));layout();
  return()=>{disposed=true;observer.disconnect();cancelAnimationFrame(queued);delete root.dataset.masonry;delete root.dataset.columns;root.style.height='';for(const el of cards()){el.style.width='';el.style.left='';el.style.top='';}};
 },[key]);
 return ref;
}
