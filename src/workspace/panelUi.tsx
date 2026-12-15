import {createContext,useContext,useMemo,useState,useSyncExternalStore,type ReactNode,type SetStateAction} from 'react';
export type PanelUiValues=Record<string,unknown>;
export class PanelUiStore {
 private values:PanelUiValues={};private listeners=new Set<()=>void>();
 constructor(readonly panel:string){try{const raw=JSON.parse(localStorage.getItem(`yappy.panel-ui.${panel}`)??'{}');if(raw&&typeof raw==='object'&&!Array.isArray(raw))this.values=raw;}catch{}}
 get<T>(key:string,fallback:T):T{return Object.hasOwn(this.values,key)?this.values[key] as T:fallback;}
 snapshot=()=>this.values;
 subscribe=(fn:()=>void)=>{this.listeners.add(fn);return()=>{this.listeners.delete(fn);};};
 set<T>(key:string,value:T){if(Object.is(this.values[key],value))return;this.values={...this.values,[key]:value};this.publish(true);}
 replace(value:PanelUiValues){if(this.values===value||JSON.stringify(this.values)===JSON.stringify(value))return;this.values=value;this.publish(false);}
 private publish(remote:boolean){try{localStorage.setItem(`yappy.panel-ui.${this.panel}`,JSON.stringify(this.values));}catch{}this.listeners.forEach(fn=>fn());if(remote&&typeof window!=='undefined')window.dispatchEvent(new CustomEvent('yappy-panel-ui',{detail:{panel:this.panel,values:this.values}}));}
}
const stores=new Map<string,PanelUiStore>();
export function panelUiStore(id:string){let store=stores.get(id);if(!store){store=new PanelUiStore(id);stores.set(id,store);}return store;}
const Context=createContext<PanelUiStore|null>(null);
export function PanelUiProvider({panel,children}:{panel:string;children:ReactNode}){return <Context.Provider value={panelUiStore(panel)}>{children}</Context.Provider>;}
export const usePanelUi=()=>useContext(Context);
export function usePanelState<T>(key:string,initial:T|(()=>T)):[T,(next:SetStateAction<T>)=>void]{const store=usePanelUi(),[fallback,setFallback]=useState(initial);const subscribe=useMemo(()=>store?.subscribe??(()=>()=>{}),[store]);const value=useSyncExternalStore(subscribe,()=>store?store.get(key,fallback):fallback,()=>fallback);return [value,next=>{if(store)store.set(key,typeof next==='function'?(next as (current:T)=>T)(store.get(key,fallback)):next);else setFallback(next);}];}
export function usePanelScroll<T extends HTMLElement>(key:string){const store=usePanelUi();return useMemo(()=>{let cleanup:(()=>void)|undefined;return (element:T|null)=>{cleanup?.();cleanup=undefined;if(!element||!store)return;const saved=store.get<{top:number;left:number}|null>(key,null);if(saved){element.scrollTop=saved.top;element.scrollLeft=saved.left;}const save=()=>store.set(key,{top:element.scrollTop,left:element.scrollLeft});element.addEventListener('scroll',save,{passive:true});cleanup=()=>{save();element.removeEventListener('scroll',save);};};},[store,key]);}
