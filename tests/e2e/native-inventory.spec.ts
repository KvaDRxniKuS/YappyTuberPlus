import { expect, test } from '@playwright/test';
import { readFileSync } from 'node:fs';
import { PANEL_TITLES } from '../../src/engine/workspace';

test('native migration inventory covers every registered panel and module', () => {
  const inventory = readFileSync('docs/NATIVE_MVP_FEATURE_INVENTORY.md', 'utf8');
  const modules = JSON.parse(readFileSync('public/modules/index.json', 'utf8')) as { modules: string[] };
  const panelsSection = inventory.split('## Панели текущего рабочего пространства')[1].split('## Встроенные модули')[0];
  const modulesSection = inventory.split('## Встроенные модули')[1].split('## Основные границы')[0];
  for (const id of Object.keys(PANEL_TITLES)) expect(panelsSection, `panel ${id}`).toContain(`| \`${id}\` |`);
  for (const id of modules.modules) expect(modulesSection, `module ${id}`).toContain(`| \`${id}\` |`);
});
