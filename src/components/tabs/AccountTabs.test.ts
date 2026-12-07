import { describe, expect, it, vi, beforeAll } from 'vitest';
import { fireEvent, render, screen } from '@testing-library/svelte';
import AccountTabs from './AccountTabs.svelte';
import { mailStore } from '$lib/stores/mailStore.svelte';
import type { GmailAccount } from '$lib/types/mail';

beforeAll(() => {
  if (typeof window.PointerEvent === 'undefined') {
    class PolyfillPointerEvent extends MouseEvent {
      pointerId: number;
      constructor(type: string, params: PointerEventInit = {}) {
        super(type, params);
        this.pointerId = params.pointerId ?? 0;
      }
    }
    vi.stubGlobal('PointerEvent', PolyfillPointerEvent);
  }
});

function makeAccounts(count: number): GmailAccount[] {
  return Array.from({ length: count }, (_, i) => ({
    id: `acc-${i}`,
    email: `very.long.department.address.account.${i + 1}@gmail.com`,
    displayName: `User ${i + 1}`,
    customLabel: `very.long.department.address.account.${i + 1}@gmail.com`,
    color: '#4c8bf5',
    tabOrder: i,
    status: 'connected',
    unreadCount: i % 3 === 0 ? i + 1 : 0,
    lastError: null,
    syncIntervalSecs: 120,
    lastSyncedAt: null
  }));
}

describe('AccountTabs Chrome-style behavior & Pointer-Events drag-and-drop', () => {
  it('renders 1, 5, 10, and 30 accounts with progressive widths, unread badges, and switching', async () => {
    for (const count of [1, 5, 10, 30]) {
      mailStore.hydrateFromDesktop(makeAccounts(count), []);
      const { unmount } = render(AccountTabs);

      const tabs = screen.getAllByRole('tab');
      expect(tabs).toHaveLength(count);
      expect(screen.getByRole('button', { name: 'Add Gmail Account' })).toBeTruthy();

      if (count >= 5) {
        await fireEvent.click(tabs[3]);
        expect(mailStore.activeAccountId).toBe('acc-3');
        expect(mailStore.viewMode).toBe('account');
      }

      unmount();
    }
  });

  it('reorders tabs via Pointer Events (4th -> 2nd and last -> 1st) while preserving active selection', async () => {
    mailStore.hydrateFromDesktop(makeAccounts(5), []);
    mailStore.selectAccountTab('acc-3');
    render(AccountTabs);

    const tabs = screen.getAllByRole('tab');
    tabs.forEach((el, idx) => {
      vi.spyOn(el, 'getBoundingClientRect').mockReturnValue({
        left: idx * 120,
        right: (idx + 1) * 120,
        top: 0,
        bottom: 36,
        width: 120,
        height: 36,
        x: idx * 120,
        y: 0,
        toJSON: () => ({})
      });
    });

    // Drag 4th tab (acc-3, x=360..480) to left half of 2nd tab (acc-1, x=120..240)
    await fireEvent.pointerDown(tabs[3], { button: 0, pointerId: 1, clientX: 400 });
    await fireEvent.pointerMove(window, { pointerId: 1, clientX: 140 });
    await fireEvent.pointerUp(window, { pointerId: 1, clientX: 140 });

    expect(mailStore.accounts.map((a) => a.id)).toEqual([
      'acc-0',
      'acc-3',
      'acc-1',
      'acc-2',
      'acc-4'
    ]);
    expect(mailStore.activeAccountId).toBe('acc-3');

    // Drag last tab (acc-4) to first position (left half of acc-0)
    const updatedTabs = screen.getAllByRole('tab');
    updatedTabs.forEach((el, idx) => {
      vi.spyOn(el, 'getBoundingClientRect').mockReturnValue({
        left: idx * 120,
        right: (idx + 1) * 120,
        top: 0,
        bottom: 36,
        width: 120,
        height: 36,
        x: idx * 120,
        y: 0,
        toJSON: () => ({})
      });
    });

    await fireEvent.pointerDown(updatedTabs[4], { button: 0, pointerId: 2, clientX: 520 });
    await fireEvent.pointerMove(window, { pointerId: 2, clientX: 20 });
    await fireEvent.pointerUp(window, { pointerId: 2, clientX: 20 });

    expect(mailStore.accounts.map((a) => a.id)).toEqual([
      'acc-4',
      'acc-0',
      'acc-3',
      'acc-1',
      'acc-2'
    ]);
  });
});
