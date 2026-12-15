import {useLayoutEffect,type RefObject} from 'react';
/** Resize presentation only; the DOM and its controls update immediately. */
export function useDialogContentResize(dialog:RefObject<HTMLElement|null>,page:string){
 useLayoutEffect(()=>{const element=dialog.current,content=element?.querySelector<HTMLElement>('.editor-settings-fields');if(!element||!content||typeof ResizeObserver==='undefined')return;
  let last=element.getBoundingClientRect(),animation:Animation|undefined,ready=false;
  const observer=new ResizeObserver(()=>{
   const visible=element.getBoundingClientRect();if(animation){animation.cancel();animation=undefined;}
   const target=element.getBoundingClientRect(),before=ready?last:target;last=target;if(!ready){ready=true;return;}
   const style=getComputedStyle(document.documentElement),duration=parseFloat(style.getPropertyValue('--editor-motion-dialog-duration'))||0;
   if(document.documentElement.dataset.editorMotion==='off'||!duration||matchMedia('(prefers-reduced-motion: reduce)').matches)return;
   const from=visible.width!==target.width||visible.height!==target.height?visible:before;
   if(Math.abs(from.height-target.height)<1&&Math.abs(from.width-target.width)<1)return;
   animation=element.animate([{width:`${from.width}px`,height:`${from.height}px`},{width:`${target.width}px`,height:`${target.height}px`}],{duration,easing:style.getPropertyValue('--editor-motion-dialog-easing').trim()||'ease-in-out'});animation.onfinish=()=>{animation=undefined;};
  });observer.observe(content);
  const cancel=()=>{if(document.documentElement.dataset.editorMotion==='off'||!parseFloat(getComputedStyle(document.documentElement).getPropertyValue('--editor-motion-dialog-duration'))||matchMedia('(prefers-reduced-motion: reduce)').matches){animation?.cancel();animation=undefined;}};
  const settings=new MutationObserver(cancel),media=matchMedia('(prefers-reduced-motion: reduce)');settings.observe(document.documentElement,{attributes:true,attributeFilter:['style','data-editor-motion']});media.addEventListener('change',cancel);
  return()=>{observer.disconnect();settings.disconnect();media.removeEventListener('change',cancel);animation?.cancel();};
 },[dialog,page]);
}
