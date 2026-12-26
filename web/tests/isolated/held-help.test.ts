// A label's help (held.svelte.ts): shown by a hold or a right click, and by `?` on its control; where a long press does
// something of its own (the visuals' dice, decision 0057), by `?` alone.
import { test } from 'node:test';
import assert from 'node:assert/strict';

(globalThis as Record<string, unknown>).$state = <T>(v: T) => v;
(globalThis as Record<string, unknown>).window = globalThis;
const { asked, held, helpShown, hideHelp } = await import('../../src/lib/visuals/held.svelte.ts');
const { HELP } = await import('../../src/lib/visuals/help.ts');

/** A button as the actions use it. */
function button() {
  const node = new EventTarget() as EventTarget & Record<string, unknown>;
  node.style = { setProperty: () => {} };
  node.closest = () => null;
  node.getBoundingClientRect = () => ({ left: 0, top: 0, bottom: 0 });
  return node as unknown as HTMLElement;
}
const send = (node: HTMLElement, type: string, more: object = {}) =>
  node.dispatchEvent(Object.assign(new Event(type, { cancelable: true }), more));
const press = async (node: HTMLElement) => {
  send(node, 'pointerdown', { button: 0, clientX: 0, clientY: 0 });
  await new Promise((r) => setTimeout(r, 500));
  send(node, 'pointerup');
};

test('a label held, or right-clicked, shows its help', async () => {
  const node = button();
  const action = held(node, 'undo');
  await press(node);
  assert.deepEqual([helpShown.open, helpShown.text], [true, HELP.undo]);
  hideHelp();
  send(node, 'contextmenu');
  assert.equal(helpShown.open, true);
  hideHelp();
  if (action) action.destroy?.();
});

test('help for a button whose long press is its own comes by ? alone', async () => {
  assert.equal(typeof asked, 'function', 'a button can have help that no hold opens');
  const node = button();
  const action = asked(node, 'randomise');
  await press(node);
  send(node, 'contextmenu');
  assert.equal(helpShown.open, false, 'the long press is the button’s own');
  send(node, 'keydown', { key: '?' });
  assert.deepEqual([helpShown.open, helpShown.text], [true, HELP.randomise]);
  if (action) action.destroy?.();
  assert.equal(helpShown.open, false, 'gone with its button');
});
