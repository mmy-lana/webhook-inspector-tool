import { flushSync, mount, unmount } from 'svelte';
import type { ComponentProps } from 'svelte';
import { afterEach, describe, expect, it, vi } from 'vitest';
import JsonView from './JsonView.svelte';

type JsonProps = ComponentProps<typeof JsonView>;

let target: HTMLDivElement | null = null;
let component: ReturnType<typeof mount> | null = null;

function renderJson(props: JsonProps): HTMLDivElement {
  target = document.createElement('div');
  document.body.appendChild(target);
  component = mount(JsonView, { target, props });
  flushSync();
  return target;
}

function text(root: HTMLElement): string {
  // Collapse the markup whitespace between Svelte text/interpolation nodes.
  return (root.textContent ?? '').replace(/\s+/g, ' ').trim();
}

function caret(root: HTMLElement, label: string): HTMLButtonElement {
  const button = root.querySelector<HTMLButtonElement>(`button[aria-label="${label}"]`);
  if (!button) throw new Error(`caret not found: ${label}`);
  return button;
}

afterEach(() => {
  if (component) unmount(component);
  component = null;
  target?.remove();
  target = null;
});

describe('JsonView recursive rendering', () => {
  it('renders nested objects and arrays with expandable carets', () => {
    const root = renderJson({
      value: {
        order: {
          id: 'ord_1',
          items: [{ sku: 'A', qty: 2 }],
          tags: ['vip'],
        },
        ok: true,
      },
    });

    // root and depth-1 nodes are open by default
    expect(caret(root, 'Collapse $').getAttribute('aria-expanded')).toBe('true');
    expect(caret(root, 'Collapse order').getAttribute('aria-expanded')).toBe('true');
    // depth-2 containers start folded with their size summary
    const foldedItems = caret(root, 'Expand items');
    expect(foldedItems.getAttribute('aria-expanded')).toBe('false');
    expect(foldedItems.textContent).toContain('+');
    expect(foldedItems.textContent).toContain('[1]');
    expect(caret(root, 'Expand tags').getAttribute('aria-expanded')).toBe('false');

    const initial = text(root);
    expect(initial).toContain('"order"');
    expect(initial).toContain('"id"');
    expect(initial).toContain('"ord_1"');
    expect(initial).toContain('"items"');
    expect(initial).toContain('"tags"');
    expect(initial).toContain('"ok"');
    expect(initial).toContain('true');
    expect(initial).not.toContain('"vip"');
    expect(initial).not.toContain('"sku"');

    // expanding the array shows its entry, still folded one level deeper
    flushSync(() => caret(root, 'Expand items').click());
    expect(caret(root, 'Collapse items').getAttribute('aria-expanded')).toBe('true');
    const entry = caret(root, 'Expand 0');
    expect(entry.textContent).toContain('{2}');
    expect(text(root)).not.toContain('"sku"');

    // expanding the entry reveals its leaves
    flushSync(() => caret(root, 'Expand 0').click());
    expect(caret(root, 'Collapse 0').getAttribute('aria-expanded')).toBe('true');
    const expanded = text(root);
    expect(expanded).toContain('"sku"');
    expect(expanded).toContain('"A"');
    expect(expanded).toContain('"qty"');
    expect(expanded).toContain('2');

    // and a folded array of strings reveals its item
    flushSync(() => caret(root, 'Expand tags').click());
    expect(text(root)).toContain('"vip"');
  });

  it('renders empty objects and arrays as {} and [] instead of stringifying them', () => {
    const root = renderJson({ value: { emptyObject: {}, emptyArray: [], nested: { inner: [] } } });
    const out = text(root);

    expect(out).toContain('"emptyObject": {}');
    expect(out).toContain('"emptyArray": []');
    expect(out).toContain('"inner": []');
    expect(out).not.toContain('[object Object]');
    expect(out).not.toContain('""');
    // empty containers are leaves: only the root and the expanded "nested" object have carets
    expect(root.querySelectorAll('button.caret')).toHaveLength(2);
  });

  it('renders strings, numbers, booleans and null with JSON escaping', () => {
    const root = renderJson({
      value: { text: 'say "hi"\nnext', count: -12.5, flag: false, nothing: null },
    });
    const out = text(root);
    expect(out).toContain('"text": "say \\"hi\\"\\nnext"');
    expect(out).toContain('"count": -12.5');
    expect(out).toContain('"flag": false');
    expect(out).toContain('"nothing": null');
    expect(root.querySelector('.tok-null')?.textContent).toBe('null');
    expect(root.querySelector('.tok-boolean')?.textContent).toBe('false');
    expect(root.querySelector('.tok-number')?.textContent).toBe('-12.5');
    expect(root.querySelector('.tok-string')?.textContent).toBe('"say \\"hi\\"\\nnext"');
  });

  it('renders root primitives and empty containers without a caret', () => {
    expect(text(renderJson({ value: 'plain' }))).toBe('"plain"');
    unmountNeeded();
    expect(text(renderJson({ value: 42 }))).toBe('42');
    unmountNeeded();
    expect(text(renderJson({ value: true }))).toBe('true');
    unmountNeeded();
    expect(text(renderJson({ value: null }))).toBe('null');
    unmountNeeded();
    const empty = renderJson({ value: {} });
    expect(text(empty)).toBe('{}');
    expect(empty.querySelectorAll('button.caret')).toHaveLength(0);
  });

  it('toggles expansion and collapse for a node and reports toggles', () => {
    const onToggle = vi.fn();
    const root = renderJson({ value: { a: { b: { c: 1 } } }, onToggle });

    const rootCaret = caret(root, 'Collapse $');
    flushSync(() => rootCaret.click());
    expect(caret(root, 'Expand $').getAttribute('aria-expanded')).toBe('false');
    expect(text(root)).not.toContain('"a"');
    expect(onToggle).toHaveBeenCalledWith('$');

    flushSync(() => caret(root, 'Expand $').click());
    expect(text(root)).toContain('"a"');
    // children return to their default fold state
    expect(caret(root, 'Expand b').getAttribute('aria-expanded')).toBe('false');

    flushSync(() => caret(root, 'Expand b').click());
    expect(text(root)).toContain('"c"');
    expect(text(root)).toContain('1');
    expect(onToggle).toHaveBeenLastCalledWith('b');

    flushSync(() => caret(root, 'Collapse b').click());
    expect(text(root)).not.toContain('"c"');
  });

  it('renders untrusted keys and values as inert text', () => {
    const payload = JSON.parse(
      '{"<img src=x onerror=alert(1)>":"<script>alert(1)</script>","__proto__":{"polluted":true},"ok":1}',
    );
    const root = renderJson({ value: payload });

    expect(root.querySelector('img, script')).toBeNull();
    expect(text(root)).toContain('<script>alert(1)</script>');
    expect(text(root)).toContain('"__proto__"');
    expect(({} as Record<string, unknown>).polluted).toBeUndefined();
  });
});

/** Unmount between several renders inside a single test. */
function unmountNeeded(): void {
  if (component) unmount(component);
  component = null;
  target?.remove();
  target = null;
}
