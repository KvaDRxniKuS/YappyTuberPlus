import {test,expect} from '@playwright/test';
import React from 'react';
import {renderToString} from 'react-dom/server';
import {PanelUiStore,PanelUiProvider,usePanelState} from '../../src/workspace/panelUi';
test('panel stores isolate independent views and preserve null values',()=>{const a=new PanelUiStore('a'),b=new PanelUiStore('b');let count=0;const stop=a.subscribe(()=>count++);a.set('cursor',10);a.set('cursor',10);a.set('nullable',null);expect(count).toBe(2);expect(a.get('nullable',1)).toBeNull();expect(b.get('cursor',0)).toBe(0);stop();a.set('cursor',20);expect(count).toBe(2);});
test('panel state renders on server without browser globals',()=>{function View(){const [value]=usePanelState('key',()=>42);return React.createElement('span',null,value);}expect(renderToString(React.createElement(PanelUiProvider,{panel:'ssr',children:React.createElement(View)}))).toContain('42');});
