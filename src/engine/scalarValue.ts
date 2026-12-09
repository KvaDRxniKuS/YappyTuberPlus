/** Literal/source contract shared by data fields. No eval or implicit zero fallback. */
export function scalarValue(value:unknown):number|string|null {
 if(typeof value==='number')return Number.isFinite(value)?value:null;
 if(typeof value!=='string')return null;
 const text=value.trim();if(!text)return null;
 const number=Number(text.replace(',','.'));
 if(Number.isFinite(number))return number;
 return /^[A-Za-z_]\w*(?:\.[A-Za-z_]\w*)*$/.test(text)?text:null;
}
export function scalarExpression(value:unknown):string|null {
 const parsed=scalarValue(value);
 return parsed===null?null:typeof parsed==='number'?(parsed<0?`(${parsed})`:String(parsed)):parsed;
}
