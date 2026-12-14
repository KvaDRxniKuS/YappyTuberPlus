import {expect,test} from '@playwright/test';
test('canvas selection, child creation, subtree reparenting and deletion use one persistent inspector',async({page})=>{
 await page.goto('/tests/fixtures/physics-tree.html');
 const config=async()=>JSON.parse((await page.getByTestId('config').textContent())!);
 const canvas=page.locator('svg.physics-preview');
 await expect.poll(()=>canvas.evaluate(svg=>{const view=(svg as SVGSVGElement).viewBox.baseVal,style=getComputedStyle(svg);return Math.abs(view.width-(parseFloat(style.width)-parseFloat(style.borderLeftWidth)-parseFloat(style.borderRightWidth)))+Math.abs(view.height-(parseFloat(style.height)-parseFloat(style.borderTopWidth)-parseFloat(style.borderBottomWidth)));})).toBeLessThan(.1);
 const before=await canvas.getAttribute('viewBox');
 await page.getByRole('button',{name:'Выбрать звено left',exact:true}).press('Enter');
 await expect(page.getByRole('textbox',{name:'Имя выхода звена'})).toHaveValue('left');
 await page.getByRole('combobox',{name:'Родитель звена',exact:true}).fill('right');
 await page.getByRole('combobox',{name:'Родитель звена',exact:true}).press('Enter');
 let nodes=(await config()).chains[0].nodes;
 expect(nodes.find((n:any)=>n.name==='left').parent).toBe('right');
 expect(nodes.find((n:any)=>n.name==='tip').parent).toBe('left');
 await expect(canvas).toHaveAttribute('viewBox',before!);
 await page.getByRole('button',{name:'+ Дочернее звено',exact:true}).click();
 await expect(page.getByRole('textbox',{name:'Имя выхода звена'})).toHaveValue('node_5');
 nodes=(await config()).chains[0].nodes;expect(nodes[4].parent).toBe('left');
 await page.getByRole('button',{name:'Перейти к родителю',exact:true}).click();
 await page.getByRole('button',{name:'Удалить звено — дети перейдут к родителю',exact:true}).click();
 nodes=(await config()).chains[0].nodes;
 expect(nodes.some((n:any)=>n.name==='left')).toBe(false);
 expect(nodes.find((n:any)=>n.name==='tip').parent).toBe('right');
 expect(nodes.find((n:any)=>n.name==='node_5').parent).toBe('right');
 await expect(page.locator('.physics-inspector')).toHaveCount(1);
 await expect(canvas).toHaveAttribute('viewBox',before!);
 await page.setViewportSize({width:360,height:900});
 await expect.poll(()=>page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth)).toBe(true);
});

test('line hit selects a node and empty canvas keeps the inspector mounted',async({page})=>{
 await page.goto('/tests/fixtures/physics-tree.html');
 const line=page.locator('line[data-node="right"]');
 const box=await line.boundingBox();expect(box).toBeTruthy();
 await page.mouse.click(box!.x+box!.width*.5,box!.y+box!.height*.5);
 await expect(page.getByRole('textbox',{name:'Имя выхода звена'})).toHaveValue('right');
 const svg=await page.locator('svg.physics-preview').boundingBox();
 await page.mouse.click(svg!.x+svg!.width-20,svg!.y+svg!.height-20);
 await expect(page.locator('.physics-inspector')).toContainText('Выберите звено или основание');
 await expect(page.locator('.physics-inspector')).toHaveCount(1);
});

test('renaming a parent keeps child edges and parent picker excludes the whole selected subtree',async({page})=>{
 await page.goto('/tests/fixtures/physics-tree.html');
 await page.getByRole('button',{name:'Выбрать звено left',exact:true}).press('Enter');
 const name=page.getByRole('textbox',{name:'Имя выхода звена'});
 await name.fill('branch');await name.press('Enter');
 await expect(name).toHaveValue('branch');
 const nodes=JSON.parse((await page.getByTestId('config').textContent())!).chains[0].nodes;
 expect(nodes.find((n:any)=>n.name==='tip').parent).toBe('branch');
 const parent=page.getByRole('combobox',{name:'Родитель звена',exact:true});
 await parent.click();
 await expect(page.getByRole('option').filter({hasText:'tip'})).toHaveCount(0);
 await expect(page.getByRole('option').filter({hasText:'branch'})).toHaveCount(0);
 await expect(page.getByRole('option').filter({hasText:'right'})).toHaveCount(1);
 await page.keyboard.press('Escape');
 await page.getByRole('button',{name:'К основанию',exact:true}).click();
 await expect(page.getByRole('button',{name:'Удалить звено — дети перейдут к родителю',exact:true})).toHaveCount(0);
});

test('splitter and canvas height handles resize without modifying physics data',async({page})=>{
 await page.goto('/tests/fixtures/physics-tree.html');
 await page.getByRole('button',{name:'Выбрать звено left',exact:true}).press('Enter');
 const authored=await page.getByTestId('config').textContent();
 const canvas=page.locator('svg.physics-preview'),inspector=page.locator('.physics-inspector');
 const a=(await canvas.boundingBox())!,p=(await inspector.boundingBox())!;
 expect(p.x).toBeGreaterThan(a.x+a.width);
 const divider=page.getByRole('separator',{name:'Ширина параметров физики'});
 const d=(await divider.boundingBox())!;
 await page.mouse.move(d.x+d.width/2,d.y+d.height/2);await page.mouse.down();await page.mouse.move(d.x-60,d.y+d.height/2);await page.mouse.up();
 expect((await inspector.boundingBox())!.width).toBeGreaterThan(p.width+30);
 const height=page.getByRole('separator',{name:'Высота канвы физики'}),h=(await height.boundingBox())!;
 const previous=(await canvas.boundingBox())!.height;
 await page.mouse.move(h.x+h.width/2,h.y+h.height/2);await page.mouse.down();await page.mouse.move(h.x+h.width/2,h.y+156);await page.mouse.up();
 expect((await canvas.boundingBox())!.height).toBeGreaterThan(previous+100);
 const draggedHeight=Number(await height.getAttribute('aria-valuenow'));
 await height.press('ArrowDown');
 await expect(height).toHaveAttribute('aria-valuenow',String(draggedHeight+20));
 expect(await page.getByTestId('config').textContent()).toBe(authored);
 const parent=page.locator('.physics-parent'),children=page.locator('.physics-children');
 expect(await parent.evaluate(el=>!!(el.compareDocumentPosition(document.querySelector('.physics-children')!)&Node.DOCUMENT_POSITION_FOLLOWING))).toBe(true);
 await expect(children).toContainText('tip');
 for(const width of [420,360]){await page.setViewportSize({width,height:1000});await expect.poll(()=>inspector.evaluate(el=>el.scrollWidth<=el.clientWidth+1)).toBe(true);}
});
