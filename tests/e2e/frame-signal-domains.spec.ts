import { expect, test } from '@playwright/test';
import { createFrameSignal, frameProduced, onFrameProduced } from '../../src/engine/frameSignal';

test('independent domains do not wake each other or the existing editor signal', () => {
  const output = createFrameSignal();
  const editor = createFrameSignal();
  let outputFrames = 0, editorFrames = 0, legacyFrames = 0;
  const offOutput = output.subscribe(() => outputFrames++);
  const offEditor = editor.subscribe(() => editorFrames++);
  const offLegacy = onFrameProduced(() => legacyFrames++);
  try {
    output.emit(); output.emit();
    expect([outputFrames, editorFrames, legacyFrames]).toEqual([2, 0, 0]);
    editor.emit(); frameProduced();
    expect([outputFrames, editorFrames, legacyFrames]).toEqual([2, 1, 1]);
    offOutput(); output.emit();
    expect(outputFrames).toBe(2);
  } finally { offOutput(); offEditor(); offLegacy(); }
});
