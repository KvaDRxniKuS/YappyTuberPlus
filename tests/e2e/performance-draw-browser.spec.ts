import { expect, test } from '@playwright/test';

test('diagnostics samples actual editor scene draw calls without driving frames', async ({ page }) => {
  await page.goto('/');
  await expect(page.locator('.engine-status')).toHaveClass(/ready/, { timeout: 15_000 });
  await expect(page.locator('canvas').first()).toBeVisible();
  const result = await page.evaluate(async () => {
    const load = new Function('path', 'return import(path)') as (path: string) => Promise<typeof import('../../src/engine/performanceReport')>;
    const { collectPerformanceReport } = await load('/src/engine/performanceReport.ts');
    const report = await collectPerformanceReport(() => ({ scenario: 'browser-test' }), new AbortController().signal, 1200);
    return JSON.parse(report.slice(report.indexOf('\n') + 1)) as {
      sceneDrawDuration: { samples: number; p50Ms: number | null; p95Ms: number | null; p99Ms: number | null; dropped: number };
      limitations: string[];
    };
  });
  expect(result.sceneDrawDuration.samples).toBeGreaterThan(0);
  expect(result.sceneDrawDuration.dropped).toBe(0);
  expect(result.sceneDrawDuration.p50Ms).not.toBeNull();
  expect(result.sceneDrawDuration.p99Ms!).toBeGreaterThanOrEqual(result.sceneDrawDuration.p95Ms!);
  expect(result.limitations.some(line => line.includes('не время GPU'))).toBe(true);
});
