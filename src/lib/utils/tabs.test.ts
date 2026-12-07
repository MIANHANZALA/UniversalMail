import { describe, expect, it } from 'vitest';
import { applySavedAccountOrder, getTabSizing, reorderAccounts } from '$lib/utils/tabs';

describe('Chrome-style responsive tab sizing & reordering', () => {
  it('uses comfortable widths for 1-3 accounts and progressively shrinks for 5, 10, and 20+ accounts', () => {
    const s1 = getTabSizing(1);
    const s3 = getTabSizing(3);
    const s5 = getTabSizing(5);
    const s10 = getTabSizing(10);
    const s20 = getTabSizing(20);

    expect(s1).toEqual(s3);
    expect(s1.basis).toBeGreaterThan(s5.basis);
    expect(s5.basis).toBeGreaterThan(s10.basis);
    expect(s10.basis).toBeGreaterThan(s20.basis);
    expect(s20.minWidth).toBeGreaterThanOrEqual(80);
  });

  it('reorders accounts cleanly and normalizes tabOrder', () => {
    const base = [
      { id: 'a1', tabOrder: 0 },
      { id: 'a2', tabOrder: 1 },
      { id: 'a3', tabOrder: 2 },
      { id: 'a4', tabOrder: 3 },
      { id: 'a5', tabOrder: 4 }
    ];

    // Move 4th tab (index 3) to 2nd position (index 1)
    const r1 = reorderAccounts(base, 'a4', 1);
    expect(r1.map((a) => a.id)).toEqual(['a1', 'a4', 'a2', 'a3', 'a5']);
    expect(r1.map((a) => a.tabOrder)).toEqual([0, 1, 2, 3, 4]);

    // Move last tab (a5) to 1st position (index 0)
    const r2 = reorderAccounts(r1, 'a5', 0);
    expect(r2.map((a) => a.id)).toEqual(['a5', 'a1', 'a4', 'a2', 'a3']);

    // Move first tab (a5) to the end (index 4)
    const r3 = reorderAccounts(r2, 'a5', 4);
    expect(r3.map((a) => a.id)).toEqual(['a1', 'a4', 'a2', 'a3', 'a5']);
  });

  it('applies saved order, appends new accounts at the end, and ignores removed IDs', () => {
    const incoming = [
      { id: 'a1', tabOrder: 0 },
      { id: 'a2', tabOrder: 1 },
      { id: 'a4', tabOrder: 2 },
      { id: 'a6-new', tabOrder: 3 }
    ];
    const saved = ['a4', 'a3-removed', 'a1', 'a2'];

    const result = applySavedAccountOrder(incoming, saved);
    expect(result.map((a) => a.id)).toEqual(['a4', 'a1', 'a2', 'a6-new']);
    expect(result.map((a) => a.tabOrder)).toEqual([0, 1, 2, 3]);
  });
});
