import { describe, expect, it, vi } from 'vitest';
import { MailStore, THEME_STORAGE_KEY } from '$lib/stores/mailStore.svelte';
import { ACCOUNT_ORDER_STORAGE_KEY } from '$lib/utils/tabs';

describe('MailStore Multi-Account & Unified Inbox', () => {
  it('preserves independent navigation state across account tabs', () => {
    const store = new MailStore();
    store.selectAccountTab('acc-business');
    store.selectFolder('sent');
    expect(store.activeNavState.folder).toBe('sent');

    store.selectAccountTab('acc-personal');
    expect(store.activeNavState.folder).toBe('inbox');

    store.selectAccountTab('acc-business');
    expect(store.activeNavState.folder).toBe('sent');
  });

  it('filters Unified Inbox by account, unread, and attachments', () => {
    const store = new MailStore();
    store.selectUnifiedInbox();
    store.unifiedFilters.accountId = 'acc-business';
    store.unifiedFilters.hasAttachmentsOnly = true;

    const list = store.filteredEmails;
    expect(list.length).toBeGreaterThan(0);
    expect(list.every((m) => m.accountId === 'acc-business' && m.attachments.length > 0)).toBe(true);
  });

  it('binds replies strictly to the originating Gmail account even from Unified Inbox', () => {
    const store = new MailStore();
    store.selectUnifiedInbox();
    const supportEmail = store.emails.find((m) => m.accountId === 'acc-support')!;
    store.openReply(supportEmail, 'reply');

    expect(store.compose.isOpen).toBe(true);
    expect(store.compose.fromAccountId).toBe('acc-support');
    expect(store.compose.originatingAccountId).toBe('acc-support');
    expect(store.compose.to).toBe(supportEmail.fromEmail);
  });

  it('supports archive, trash, and restore while keeping unread counters accurate', () => {
    const store = new MailStore();
    const beforeUnread = store.getUnreadCountForAccount('acc-business');
    store.archiveEmail('msg-101');
    expect(store.getUnreadCountForAccount('acc-business')).toBe(beforeUnread - 1);

    store.moveToTrash('msg-105');
    expect(store.emails.find((e) => e.id === 'msg-105')?.folder).toBe('trash');

    store.restoreFromTrash('msg-105');
    expect(store.emails.find((e) => e.id === 'msg-105')?.folder).toBe('inbox');
  });

  it('registers newly connected Gmail accounts and updates on reconnect without duplicating tabs', () => {
    const store = new MailStore();
    const initialCount = store.accounts.length;

    store.upsertConnectedAccount({
      id: 'acc-live-1',
      email: 'new.account@gmail.com',
      displayName: 'new.account',
      customLabel: 'new.account@gmail.com',
      color: '#06b6d4',
      tabOrder: initialCount,
      status: 'connected',
      unreadCount: 0,
      lastError: null,
      syncIntervalSecs: 120,
      lastSyncedAt: new Date().toISOString()
    });

    expect(store.accounts.length).toBe(initialCount + 1);
    expect(store.activeAccountId).toBe('acc-live-1');
    expect(store.viewMode).toBe('account');

    // Reconnect same email updates instead of duplicating
    store.upsertConnectedAccount({
      id: 'acc-live-1',
      email: 'new.account@gmail.com',
      displayName: 'new.account',
      customLabel: 'Work Alias',
      color: '#10b981',
      tabOrder: initialCount,
      status: 'connected',
      unreadCount: 0,
      lastError: null,
      syncIntervalSecs: 120,
      lastSyncedAt: new Date().toISOString()
    });

    expect(store.accounts.length).toBe(initialCount + 1);
    expect(store.getAccountById('acc-live-1')?.customLabel).toBe('Work Alias');
  });

  it('hydrates desktop state without mock accounts and creates account-specific reconnect notifications', () => {
    const store = new MailStore();
    store.hydrateFromDesktop(
      [
        {
          id: 'real-1',
          email: 'real1@gmail.com',
          displayName: 'real1',
          customLabel: 'Real Work',
          color: '#4c8bf5',
          tabOrder: 0,
          status: 'connected',
          unreadCount: 1,
          lastError: null,
          syncIntervalSecs: 120,
          lastSyncedAt: new Date().toISOString()
        },
        {
          id: 'real-2',
          email: 'real2@gmail.com',
          displayName: 'real2',
          customLabel: 'Real Support',
          color: '#f59e0b',
          tabOrder: 1,
          status: 'needs_reconnect',
          unreadCount: 0,
          lastError: 'OAuth refresh token expired or revoked.',
          syncIntervalSecs: 120,
          lastSyncedAt: null
        }
      ],
      []
    );

    expect(store.accounts.map((a) => a.id)).toEqual(['real-1', 'real-2']);
    expect(store.notifications).toHaveLength(1);
    expect(store.notifications[0].accountId).toBe('real-2');
    expect(store.notifications[0].accountLabel).toBe('Real Support');
  });

  it('toggles Light/Dark theme, persists to localStorage, and restores on restart', () => {
    const backing = new Map<string, string>();
    const memoryStorage = {
      getItem: (k: string) => backing.get(k) ?? null,
      setItem: (k: string, v: string) => {
        backing.set(k, v);
      },
      removeItem: (k: string) => {
        backing.delete(k);
      },
      clear: () => backing.clear()
    };
    vi.stubGlobal('localStorage', memoryStorage);

    const store1 = new MailStore();
    expect(store1.effectiveTheme).toBe('dark');

    store1.toggleTheme();
    expect(store1.effectiveTheme).toBe('light');
    expect(memoryStorage.getItem(THEME_STORAGE_KEY)).toBe('light');
    expect(document.documentElement.getAttribute('data-theme')).toBe('light');

    // Simulate app restart with a fresh MailStore instance
    const store2 = new MailStore();
    expect(store2.settings.theme).toBe('light');
    expect(store2.effectiveTheme).toBe('light');

    store2.toggleTheme();
    expect(store2.effectiveTheme).toBe('dark');
    expect(memoryStorage.getItem(THEME_STORAGE_KEY)).toBe('dark');
    expect(document.documentElement.getAttribute('data-theme')).toBe('dark');

    store2.setTheme('system');
    store2.setSystemPrefersLight(true);
    expect(store2.effectiveTheme).toBe('light');

    vi.unstubAllGlobals();
  });

  it('reorders tabs, preserves active selection, persists across restarts, handles add/remove/reconnect', () => {
    const backing = new Map<string, string>();
    const memoryStorage = {
      getItem: (k: string) => backing.get(k) ?? null,
      setItem: (k: string, v: string) => {
        backing.set(k, v);
      },
      removeItem: (k: string) => {
        backing.delete(k);
      },
      clear: () => backing.clear()
    };
    vi.stubGlobal('localStorage', memoryStorage);

    const store1 = new MailStore();
    const initialIds = store1.accounts.map((a) => a.id);
    expect(initialIds).toEqual([
      'acc-business',
      'acc-personal',
      'acc-support',
      'acc-marketing',
      'acc-projects'
    ]);

    // 1. Select 4th account and move it (4th -> 2nd)
    store1.selectAccountTab('acc-marketing');
    store1.reorderAccount('acc-marketing', 1);
    expect(store1.accounts.map((a) => a.id)).toEqual([
      'acc-business',
      'acc-marketing',
      'acc-personal',
      'acc-support',
      'acc-projects'
    ]);
    // Active selection preserved
    expect(store1.activeAccountId).toBe('acc-marketing');

    // 2. Move last tab to first position
    store1.reorderAccount('acc-projects', 0);
    expect(store1.accounts[0].id).toBe('acc-projects');

    // 3. Move a tab to the end
    store1.reorderAccount('acc-projects', store1.accounts.length - 1);
    expect(store1.accounts[store1.accounts.length - 1].id).toBe('acc-projects');

    // 4. Verify persistence after simulated app/Windows restart
    const savedRaw = memoryStorage.getItem(ACCOUNT_ORDER_STORAGE_KEY);
    expect(savedRaw).toBeTruthy();

    const store2 = new MailStore();
    expect(store2.accounts.map((a) => a.id)).toEqual(store1.accounts.map((a) => a.id));

    // 5. Adding a new account places it at the end by default
    store2.upsertConnectedAccount({
      id: 'acc-new-6',
      email: 'new6@gmail.com',
      displayName: 'new6',
      customLabel: 'new6@gmail.com',
      color: '#06b6d4',
      tabOrder: 0,
      status: 'connected',
      unreadCount: 0,
      lastError: null,
      syncIntervalSecs: 120,
      lastSyncedAt: null
    });
    expect(store2.accounts[store2.accounts.length - 1].id).toBe('acc-new-6');

    // 6. Reconnecting an existing account preserves its position (index 1: acc-marketing)
    store2.upsertConnectedAccount({
      id: 'acc-marketing',
      email: 'growth@acme-studio.gmail.com',
      displayName: 'Growth & Launches',
      customLabel: 'Marketing Gmail',
      color: '#a855f7',
      tabOrder: 99,
      status: 'connected',
      unreadCount: 1,
      lastError: null,
      syncIntervalSecs: 300,
      lastSyncedAt: null
    });
    expect(store2.accounts[1].id).toBe('acc-marketing');

    // 7. Removing an account cleanly updates saved ordering
    store2.removeAccount('acc-personal');
    expect(store2.accounts.some((a) => a.id === 'acc-personal')).toBe(false);
    const persistedAfterRemove = JSON.parse(
      memoryStorage.getItem(ACCOUNT_ORDER_STORAGE_KEY) ?? '[]'
    ) as string[];
    expect(persistedAfterRemove).not.toContain('acc-personal');
    expect(persistedAfterRemove[persistedAfterRemove.length - 1]).toBe('acc-new-6');

    vi.unstubAllGlobals();
  });

  it('supports bulk mark-read, archive, trash, and snooze/unsnooze', async () => {
    const store = new MailStore();
    store.toggleSelectEmail('msg-101');
    store.toggleSelectEmail('msg-102');
    expect(store.selectedEmailIds).toHaveLength(2);

    await store.bulkMarkRead(true);
    expect(store.selectedEmailIds).toHaveLength(0);
    expect(store.emails.find((e) => e.id === 'msg-101')?.isUnread).toBe(false);
    expect(store.emails.find((e) => e.id === 'msg-102')?.isUnread).toBe(false);

    store.snoozeEmail('msg-101', 4);
    expect(store.snoozedEmailIds['msg-101']).toBeGreaterThan(Date.now());
    store.unsnoozeEmail('msg-101');
    expect(store.snoozedEmailIds['msg-101']).toBeUndefined();
    expect(store.emails.find((e) => e.id === 'msg-101')?.folder).toBe('inbox');
  });

  it('applies incremental SyncDelta updates in place without reloading the entire inbox', () => {
    const store = new MailStore();
    const initialTotal = store.emails.length;

    store.applySyncDelta({
      accountId: 'acc-business',
      unreadCount: 3,
      deletedEmailIds: ['msg-105'],
      upsertedEmails: [
        {
          id: 'acc-business:new-99',
          gmailMessageId: 'new-99',
          accountId: 'acc-business',
          threadId: 'acc-business:t99',
          fromName: 'Stripe',
          fromEmail: 'alerts@stripe.com',
          to: ['founder@acme-studio.gmail.com'],
          cc: [],
          subject: 'Instant History API Delivery',
          snippet: 'Arrived in 5s',
          bodyText: 'Arrived in 5s',
          bodyHtmlSanitized: '<p>Arrived in 5s</p>',
          hasRemoteImages: false,
          isUnread: true,
          isStarred: false,
          folder: 'inbox',
          labelIds: ['INBOX', 'UNREAD'],
          attachments: [],
          internalDate: Date.now()
        }
      ]
    });

    expect(store.emails.length).toBe(initialTotal);
    expect(store.emails.some((e) => e.id === 'msg-105')).toBe(false);
    expect(store.emails[0].id).toBe('acc-business:new-99');
    expect(store.getAccountById('acc-business')?.unreadCount).toBe(3);
  });
});
