import {useLayoutEffect,useRef} from 'react';

export interface MasonryItem {height:number;fullWidth?:boolean}
export function moduleMasonry(width:number,minWidth:number,items:readonly MasonryItem[],gap=8,columnCount?:number){
 const capacity=Math.max(1,Math.floor((Math.max(0,width)+gap)/(Math.max(1,minWidth)+gap)));
 const columns=Math.max(1,Math.min(capacity,columnCount??capacity));
 const cardWidth=Math.max(0,(width-gap*(columns-1))/columns),bottom=Array(columns).fill(0) as number[];
 const boxes=Array<{left:number;top:number;width:number;height:number}>(items.length);
 let group:number[]=[];
 const flush=()=>{
  // Longest first prevents a tracker from starting below several short cards.
  // Only positions change; boxes stay indexed by the canonical model array.
  if(columns>1)group.sort((a,b)=>items[b].height-items[a].height||a-b);
  for(const index of group){const item=items[index],top=Math.min(...bottom),column=bottom.indexOf(top);bottom[column]=top+item.height+gap;boxes[index]={left:column*(cardWidth+gap),top,width:cardWidth,height:item.height};}
  group=[];
 };
 items.forEach((item,index)=>{
  if(!item.fullWidth){group.push(index);return;}
  flush();const top=Math.max(...bottom);bottom.fill(top+item.height+gap);boxes[index]={left:0,top,width,height:item.height};
 });
 flush();
 return {columns,cardWidth,boxes,height:items.length?Math.max(0,...bottom)-gap:0};
}
export function chooseModuleColumns(candidates:readonly {columns:number;height:number}[]){
 let best=1,score=Infinity;
 for(const candidate of [...candidates].sort((a,b)=>a.columns-b.columns)){
  const next=candidate.height*(1+.35*(candidate.columns-1));
  if(next<score-.5){best=candidate.columns;score=next;}
 }
 return best;
}

/** A wide open card is a local barrier, not a minimum for every other card. */
export function moduleCardWidths(width:number,columns:number,minimums:readonly number[],fullWidths:readonly boolean[],gap=8){
 const cardWidth=Math.max(0,(width-gap*(columns-1))/columns);
 return minimums.map((minimum,i)=>({fullWidth:!!fullWidths[i]||minimum>cardWidth+.5,width:fullWidths[i]||minimum>cardWidth+.5?width:cardWidth}));
}

/** Measure alternatives offscreen, never by repeatedly resizing live widgets. */
export function useModuleMasonry(key:string){
 const ref=useRef<HTMLDivElement>(null);
 useLayoutEffect(()=>{
  const root=ref.current;if(!root)return;let queued=0,disposed=false,lastGeometry='';
  const cards=()=>Array.from(root.children).filter((el):el is HTMLElement=>el instanceof HTMLElement&&el.hasAttribute('data-module-card'));
  const geometry=(elements:HTMLElement[])=>`${root.clientWidth}|${elements.map(el=>`${el.offsetWidth}:${el.offsetHeight}`).join('|')}`;
  const layout=()=>{
   queued=0;if(disposed)return;const elements=cards(),width=root.clientWidth;if(!width)return;
   if(!elements.length){delete root.dataset.masonry;root.style.height='';return;}
   const signature=geometry(elements);if(signature===lastGeometry)return;
   const minimums=elements.map(el=>Number(el.dataset.minWidth)||260);
   const explicit=elements.map(el=>el.dataset.fullWidth==='true');
   const automatic=minimums.filter((_,i)=>!explicit[i]);
   const minimum=Math.max(260,automatic.length?Math.min(...automatic):260);
   const capacity=Math.min(Math.max(1,elements.filter(el=>el.dataset.fullWidth!=='true').length),moduleMasonry(width,minimum,[]).columns);
   const probe=root.cloneNode(false) as HTMLDivElement;
   probe.removeAttribute('id');probe.setAttribute('aria-hidden','true');probe.setAttribute('inert','');probe.dataset.masonry='true';
   probe.style.cssText=`position:fixed;left:-100000px;top:0;width:${width}px;height:0;visibility:hidden;pointer-events:none;contain:layout style;`;
   const copies=elements.map(el=>{
    const copy=el.cloneNode(true) as HTMLElement;copy.removeAttribute('id');
    copy.querySelectorAll('[id]').forEach(node=>node.removeAttribute('id'));
    copy.querySelectorAll('[autofocus]').forEach(node=>node.removeAttribute('autofocus'));
    copy.querySelectorAll('audio,video,iframe,object,embed').forEach(node=>node.remove());
    probe.append(copy);return copy;
   });
   root.parentElement?.append(probe);
   let selected=1;
   try{
    const candidates=[];
    for(let columns=1;columns<=capacity;columns++){
     const sizing=moduleCardWidths(width,columns,minimums,explicit);
     copies.forEach((el,i)=>{el.style.width=`${sizing[i].width}px`;});
     const items=copies.map((el,i)=>({height:el.getBoundingClientRect().height,fullWidth:sizing[i].fullWidth}));
     const result=moduleMasonry(width,minimum,items,8,columns);
     const fixed=items.filter((_,i)=>explicit[i]).reduce((sum,item)=>sum+item.height+8,0);
     candidates.push({columns,height:Math.max(0,result.height-fixed),items});
    }
    // Cards that must be full-width at the densest candidate are barriers
    // for compact groups. Remove their height consistently from every score.
    const barriers=moduleCardWidths(width,capacity,minimums,explicit).map(s=>s.fullWidth);
    selected=chooseModuleColumns(candidates.map(c=>({columns:c.columns,height:Math.max(0,c.height-c.items.reduce((sum,item,i)=>sum+(barriers[i]&&!explicit[i]?item.height+8:0),0))})));
    const compact=elements.filter((el,i)=>el.dataset.collapsed==='true'&&!explicit[i]).length;
    if(compact>=2&&capacity>=2)selected=Math.max(2,selected);
   }finally{probe.remove();}
   root.dataset.masonry='true';root.dataset.columns=String(selected);
   const sizing=moduleCardWidths(width,selected,minimums,explicit);
   elements.forEach((el,i)=>{el.style.width=`${sizing[i].width}px`;});
   const result=moduleMasonry(width,minimum,elements.map((el,i)=>({height:el.getBoundingClientRect().height,fullWidth:sizing[i].fullWidth})),8,selected);
   result.boxes.forEach((box,i)=>{elements[i].style.left=`${box.left}px`;elements[i].style.top=`${box.top}px`;});
   root.style.height=`${result.height}px`;lastGeometry=geometry(elements);
  };
  const schedule=()=>{if(!queued&&!disposed)queued=requestAnimationFrame(layout);};
  const observer=new ResizeObserver(schedule);observer.observe(root);cards().forEach(el=>observer.observe(el));layout();
  return()=>{disposed=true;observer.disconnect();cancelAnimationFrame(queued);delete root.dataset.masonry;delete root.dataset.columns;root.style.height='';for(const el of cards()){el.style.width='';el.style.left='';el.style.top='';}};
 },[key]);
 return ref;
}
