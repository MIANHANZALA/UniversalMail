export const ACCOUNT_ORDER_STORAGE_KEY = 'universalmail.accountOrder';

export interface TabSizing {
  minWidth: number;
  maxWidth: number;
  basis: number;
}

/**
 * Computes Chrome-style progressive tab dimensions based on connected account count.
 * Fewer accounts get comfortable widths; many accounts compress down to a readable floor
 * before horizontal scrolling engages.
 */
export function getTabSizing(accountCount: number): TabSizing {
  if (accountCount <= 3) {
    return { minWidth: 112, maxWidth: 220, basis: 200 };
  }
  if (accountCount <= 6) {
    return { minWidth: 104, maxWidth: 185, basis: 168 };
  }
  if (accountCount <= 12) {
    return { minWidth: 96, maxWidth: 150, basis: 132 };
  }
  return { minWidth: 88, maxWidth: 128, basis: 108 };
}

/**
 * Immutably moves `draggedId` to `targetIndex` (0-based in the resulting array)
 * and normalizes `tabOrder` on every account without mutating account IDs.
 */
export function reorderAccounts<T extends { id: string; tabOrder: number }>(
  accounts: readonly T[],
  draggedId: string,
  targetIndex: number
): T[] {
  const fromIndex = accounts.findIndex((a) => a.id === draggedId);
  if (fromIndex === -1 || accounts.length <= 1) {
    return accounts.map((a, idx) => ({ ...a, tabOrder: idx }));
  }

  const clampedTarget = Math.max(0, Math.min(accounts.length - 1, targetIndex));
  if (fromIndex === clampedTarget) {
    return accounts.map((a, idx) => ({ ...a, tabOrder: idx }));
  }

  const next = [...accounts];
  const [moved] = next.splice(fromIndex, 1);
  next.splice(clampedTarget, 0, moved);
  return next.map((a, idx) => ({ ...a, tabOrder: idx }));
}

/**
 * Orders accounts according to `savedIds`, appending any newly added accounts
 * at the end and ignoring removed IDs.
 */
export function applySavedAccountOrder<T extends { id: string; tabOrder: number }>(
  accounts: readonly T[],
  savedIds: readonly string[]
): T[] {
  if (savedIds.length === 0) {
    return accounts.map((a, idx) => ({ ...a, tabOrder: idx }));
  }

  const byId = new Map(accounts.map((a) => [a.id, a]));
  const ordered: T[] = [];
  const seen = new Set<string>();

  for (const id of savedIds) {
    const found = byId.get(id);
    if (found && !seen.has(id)) {
      ordered.push(found);
      seen.add(id);
    }
  }

  for (const acc of accounts) {
    if (!seen.has(acc.id)) {
      ordered.push(acc);
      seen.add(acc.id);
    }
  }

  return ordered.map((a, idx) => ({ ...a, tabOrder: idx }));
}

export function loadSavedAccountOrder(): string[] {
  try {
    if (typeof localStorage === 'undefined') return [];
    const raw = localStorage.getItem(ACCOUNT_ORDER_STORAGE_KEY);
    if (!raw) return [];
    const parsed: unknown = JSON.parse(raw);
    if (Array.isArray(parsed)) {
      return parsed.filter((item): item is string => typeof item === 'string');
    }
  } catch {
    // Ignore storage errors
  }
  return [];
}

export function saveAccountOrder(ids: readonly string[]): void {
  try {
    if (typeof localStorage === 'undefined') return;
    localStorage.setItem(ACCOUNT_ORDER_STORAGE_KEY, JSON.stringify([...ids]));
  } catch {
    // Ignore storage errors
  }
}
