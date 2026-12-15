/** Animate an inert presentation snapshot after React has already closed the dialog.
 * No component, handlers, editor or project state is retained by the snapshot. */
export function installDialogExitMotion(){
 const exits=new Map<string,{element:HTMLElement;animation:Animation}>();
 const label=(element:HTMLElement)=>element.querySelector<HTMLElement>('[role=dialog]')?.getAttribute('aria-label')??'';
 const duration=()=>parseFloat(getComputedStyle(document.documentElement).getPropertyValue('--editor-motion-dialog-duration'))||0;
 const stop=(key:string)=>{const old=exits.get(key);if(old){exits.delete(key);old.animation.cancel();old.element.remove();}};
 const backdrops=(node:Node)=>node instanceof HTMLElement?(node.matches('.dialog-backdrop')?[node]:Array.from(node.querySelectorAll<HTMLElement>('.dialog-backdrop'))):[];
 const observer=new MutationObserver(records=>{
  for(const record of records)for(const node of record.addedNodes)for(const element of backdrops(node))if(!element.dataset.exitSnapshot)stop(label(element));
  for(const record of records)for(const node of record.removedNodes)for(const element of backdrops(node)){
   if(element.dataset.exitSnapshot||element.isConnected||document.documentElement.dataset.editorMotion==='off'||!duration()||matchMedia('(prefers-reduced-motion: reduce)').matches)continue;
   const key=label(element);if(!key||document.querySelector(`[role="dialog"][aria-label="${CSS.escape(key)}"]`))continue;
   stop(key);const copy=element.cloneNode(true) as HTMLElement;copy.dataset.exitSnapshot='true';copy.setAttribute('aria-hidden','true');copy.inert=true;copy.style.pointerEvents='none';
   const oldFields=element.querySelectorAll<HTMLInputElement|HTMLTextAreaElement|HTMLSelectElement>('input,textarea,select'),newFields=copy.querySelectorAll<HTMLInputElement|HTMLTextAreaElement|HTMLSelectElement>('input,textarea,select');oldFields.forEach((field,index)=>{const target=newFields[index];if(target){target.value=field.value;if(target instanceof HTMLInputElement&&field instanceof HTMLInputElement)target.checked=field.checked;}});
   copy.querySelectorAll<HTMLElement>('[id]').forEach(el=>el.removeAttribute('id'));document.body.appendChild(copy);
   const style=getComputedStyle(document.documentElement),ms=duration(),easing=style.getPropertyValue('--editor-motion-dialog-easing').trim()||'ease-in-out';
   copy.style.animation='none';const panel=copy.querySelector<HTMLElement>('.module-dialog,.overlay-dialog');if(panel)panel.style.animation='none';
   const animation=copy.animate([{opacity:1},{opacity:0}],{duration:ms,easing});panel?.animate([{transform:'translateY(0) scale(1)'},{transform:'translateY(6px) scale(.995)'}],{duration:ms,easing});
   exits.set(key,{element:copy,animation});animation.onfinish=()=>stop(key);animation.oncancel=()=>{if(exits.get(key)?.animation===animation){exits.delete(key);copy.remove();}};
  }
 });
 observer.observe(document.body,{childList:true,subtree:true});
 const cancel=()=>{if(document.documentElement.dataset.editorMotion==='off'||!duration()||matchMedia('(prefers-reduced-motion: reduce)').matches)for(const key of exits.keys())stop(key);};
 const settings=new MutationObserver(cancel);settings.observe(document.documentElement,{attributes:true,attributeFilter:['style','data-editor-motion']});const media=matchMedia('(prefers-reduced-motion: reduce)');media.addEventListener('change',cancel);
 return ()=>{observer.disconnect();settings.disconnect();media.removeEventListener('change',cancel);for(const key of exits.keys())stop(key);};
}
