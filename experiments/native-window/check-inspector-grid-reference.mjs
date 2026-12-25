// Guard the native single-object grid's field order and CSS assumptions
// against the checked-in WebView. This does not approximate browser layout.
import {readFileSync} from 'node:fs';
import assert from 'node:assert/strict';
const inspector=readFileSync('src/components/Inspector.tsx','utf8');
const css=readFileSync('src/styles.css','utf8');
const grid=readFileSync('crates/native-ui-core/tests/fixtures/inspector_grid_reference.tsv','utf8').replace(/\r\n/g,'\n');
const section=inspector.match(/id="Базовая поза"[\s\S]*?<\/Fold>/)?.[0];
assert.ok(section,'single-object base pose section missing');
const fields=[...section.matchAll(/\['([^']+)','([^']+)'\]/g)].map(m=>`${m[1]}\t${m[2]}\n`).join('');
assert.equal(fields,grid,'native field order/labels do not match WebView');
const rule=selector=>{
 const escaped=selector.replace(/[.*+?^${}()|[\]\\]/g,'\\$&');
 const match=css.match(new RegExp(`${escaped}\\s*\\{([^}]+)\\}`));
 assert.ok(match,`missing CSS rule ${selector}`);return match[1].replace(/\s+/g,' ');
};
assert.match(rule('.property-grid'),/grid-template-columns:\s*repeat\(3,\s*minmax\(94px,\s*1fr\)\)/);
assert.match(rule('.property-grid'),/gap:\s*7px 9px/);
assert.match(rule('.number-field'),/gap:\s*4px/);
assert.match(rule('.number-field > div'),/height:\s*26px/);
console.log('Single-object base pose order and grid CSS match native reference');
