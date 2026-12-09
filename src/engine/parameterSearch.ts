import type {ParamGroup,ParamItem} from './paramNames';
export type ParameterCategory='modules'|'locals'|'globals';
export function parameterCategory(group:ParamGroup):ParameterCategory{
 if(group.category)return group.category;
 if(/локаль|свои/.test(group.title))return 'locals';
 if(/глобаль/.test(group.title))return 'globals';
 return 'modules';
}
/** Subsequence matching like script completion; contiguous matches rank first. */
export function parameterScore(text:string,query:string):number{
 const s=text.toLowerCase(),q=query.trim().toLowerCase();if(!q)return 0;
 const exact=s.indexOf(q);if(exact>=0)return exact*.01;
 let at=-1,gaps=0;
 for(const char of q){const next=s.indexOf(char,at+1);if(next<0)return Infinity;gaps+=next-at-1;at=next;}
 return 10+gaps*.1+s.length*.001;
}
export function searchParameters(groups:ParamGroup[],query:string,category:ParameterCategory|'all'='all'):ParamItem[]{
 const seen=new Set<string>();
 return groups.filter(g=>category==='all'||parameterCategory(g)===category).flatMap(g=>g.items)
 .filter(item=>{if(seen.has(item.name))return false;seen.add(item.name);return true;})
 .map(item=>({item,score:Math.min(parameterScore(item.name,query),item.note?parameterScore(item.note,query)+1:Infinity)}))
 .filter(x=>Number.isFinite(x.score)).sort((a,b)=>a.score-b.score).map(x=>x.item);
}
