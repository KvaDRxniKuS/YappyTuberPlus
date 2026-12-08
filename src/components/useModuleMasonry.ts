import {useLayoutEffect,useRef} from 'react';

export interface MasonryItem {height:number;fullWidth?:boolean}
export function moduleMasonry(width:number,minWidth:number,items:readonly MasonryItem[],gap=8){
 const columns=Math.max(1,Math.floor((Math.max(0,width)+gap)/(Math.max(1,minWidth)+gap)));
 const cardWidth=Math.max(0,(width-gap*(columns-1))/columns),bottom=Array(columns).fill(0) as number[];
 const boxes=items.map(item=>{
  if(item.fullWidth){const top=Math.max(...bottom);const end=top+item.height+gap;bottom.fill(end);return {left:0,top,width,height:item.height};}
  const top=Math.min(...bottom),column=bottom.indexOf(top);bottom[column]=top+item.height+gap;
  return {left:column*(cardWidth+gap),top,width:cardWidth,height:item.height};
 });
 return {columns,cardWidth,boxes,height:items.length?Math.max(0,...bottom)-gap:0};
}

/** Equal-width, shortest-column placement. DOM and model order never change. */
export function useModuleMasonry(key:string){
 const ref=useRef<HTMLDivElement>(null);
 useLayoutEffect(()=>{
  const root=ref.current;if(!root)return;let queued=0,disposed=false;
  const cards=()=>Array.from(root.children).filter((el):el is HTMLElement=>el instanceof HTMLElement&&el.hasAttribute('data-module-card'));
  const layout=()=>{
   queued=0;if(disposed)return;const elements=cards(),width=root.clientWidth;if(!width)return;if(!elements.length){delete root.dataset.masonry;root.style.height="";return;}
   // Every automatic card must fit its declared minimum. Full-width cards do
   // not force the remainder of the list into a single column.
   const minimum=Math.max(260,...elements.filter(el=>el.dataset.fullWidth!=='true').map(el=>Number(el.dataset.minWidth)||260));
   const sizing=moduleMasonry(width,minimum,elements.map(()=>({height:0})));
   root.dataset.masonry='true';
   for(const el of elements){const w=el.dataset.fullWidth==='true'?width:sizing.cardWidth;const css=`${w}px`;if(el.style.width!==css)el.style.width=css;}
   const result=moduleMasonry(width,minimum,elements.map(el=>({height:el.getBoundingClientRect().height,fullWidth:el.dataset.fullWidth==='true'})));
   result.boxes.forEach((box,i)=>{const el=elements[i];el.style.left=`${box.left}px`;el.style.top=`${box.top}px`;});
   const height=`${result.height}px`;if(root.style.height!==height)root.style.height=height;
  };
  const schedule=()=>{if(!queued&&!disposed)queued=requestAnimationFrame(layout);};
  const observer=new ResizeObserver(schedule);observer.observe(root);cards().forEach(el=>observer.observe(el));layout();
  return()=>{disposed=true;observer.disconnect();cancelAnimationFrame(queued);delete root.dataset.masonry;root.style.height='';for(const el of cards()){el.style.width='';el.style.left='';el.style.top='';}};
 },[key]);
 return ref;
}
