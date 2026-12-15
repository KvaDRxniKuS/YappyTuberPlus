import {useLayoutEffect,useRef,type RefObject} from 'react';
/** Animate the newly committed content, never keep a second live scene mounted
 * for presentation. Interrupted switches cancel only this hook's animation.
 */
export function useTabContentMotion(root:RefObject<HTMLElement|null>,value:string,index:number,orientation:'horizontal'|'vertical'='horizontal'){
 const previous=useRef({value,index}),animation=useRef<Animation|null>(null);
 useLayoutEffect(()=>{
  const old=previous.current;previous.current={value,index};if(old.value===value)return;
  animation.current?.cancel();const element=root.current;if(!element)return;
  const style=getComputedStyle(document.documentElement),duration=parseFloat(style.getPropertyValue('--editor-motion-tabSwitch-duration'));
  if(document.documentElement.dataset.editorMotion==='off'||!duration||matchMedia('(prefers-reduced-motion: reduce)').matches)return;
  const sign=index>=old.index?1:-1,offset=orientation==='vertical'?`translateY(${sign*18}px)`:`translateX(${sign*24}px)`;
  animation.current=element.animate([{transform:offset,opacity:.45},{transform:'translate(0px,0px)',opacity:1}],{duration,easing:style.getPropertyValue('--editor-motion-tabSwitch-easing').trim()||'ease-in-out'});
 },[root,value,index,orientation]);
 useLayoutEffect(()=>{const cancel=()=>animation.current?.cancel();const observer=new MutationObserver(cancel);observer.observe(document.documentElement,{attributes:true,attributeFilter:['data-editor-motion','style']});return()=>{observer.disconnect();cancel();};},[]);
}
