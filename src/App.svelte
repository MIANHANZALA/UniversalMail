<script lang="ts">
  import { onMount } from 'svelte';
  import TopBar from '$components/navigation/TopBar.svelte';
  import Sidebar from '$components/sidebar/Sidebar.svelte';
  import EmailList from '$components/inbox/EmailList.svelte';
  import ReadingPanel from '$components/email/ReadingPanel.svelte';
  import ComposeModal from '$components/compose/ComposeModal.svelte';
  import AccountModal from '$components/account/AccountModal.svelte';
  import SettingsView from '$components/settings/SettingsView.svelte';
  import { mailStore } from '$lib/stores/mailStore.svelte';
  import {
    fetchConnectedAccounts,
    fetchEmailsPage,
    fetchLabels,
    fetchOAuthStatus,
    fetchSettingsFromBackend,
    fetchSnoozedEmails,
    isTauriRuntime,
    listenDesktopSyncEvents,
    setActiveSyncContext,
    syncAllAccounts
  } from '$lib/services/tauriBridge';

  onMount(() => {
    mailStore.applyThemeToDocument();

    let cleanupMedia: (() => void) | undefined;
    let cleanupTauriEvents: (() => void) | undefined;
    let cleanupFocus: (() => void) | undefined;
    if (typeof window !== 'undefined' && typeof window.matchMedia === 'function') {
      const media = window.matchMedia('(prefers-color-scheme: light)');
      mailStore.setSystemPrefersLight(media.matches);
      const onChange = (e: MediaQueryListEvent) => mailStore.setSystemPrefersLight(e.matches);
      media.addEventListener('change', onChange);
      cleanupMedia = () => media.removeEventListener('change', onChange);
    }

    if (typeof window !== 'undefined') {
      const reportFocus = (focused: boolean) => {
        void setActiveSyncContext(
          mailStore.viewMode === 'account' ? mailStore.activeAccountId : null,
          focused
        );
      };
      const onFocus = () => reportFocus(true);
      const onBlur = () => reportFocus(false);
      const onVis = () => reportFocus(!document.hidden);
      window.addEventListener('focus', onFocus);
      window.addEventListener('blur', onBlur);
      document.addEventListener('visibilitychange', onVis);
      cleanupFocus = () => {
        window.removeEventListener('focus', onFocus);
        window.removeEventListener('blur', onBlur);
        document.removeEventListener('visibilitychange', onVis);
      };
    }

    (async () => {
      try {
        mailStore.oauthStatus = await fetchOAuthStatus();
        if (isTauriRuntime()) {
          const [persistedAccounts, firstPage, cachedLabels, persistedSettings, persistedSnoozes] =
            await Promise.all([
              fetchConnectedAccounts(),
              fetchEmailsPage(null, null, null, 50),
              fetchLabels(),
              fetchSettingsFromBackend(),
              fetchSnoozedEmails()
            ]);
          mailStore.hydrateFromDesktop(
            persistedAccounts,
            firstPage.emails,
            cachedLabels,
            {
              hasMore: firstPage.hasMore,
              nextCursorDate: firstPage.nextCursorDate,
              nextCursorId: firstPage.nextCursorId
            },
            persistedSettings,
            persistedSnoozes
          );
          if (mailStore.selectedEmail?.bodyLoaded === false) {
            void mailStore.ensureEmailBodyLoaded(mailStore.selectedEmail.id);
          }
          void setActiveSyncContext(
            mailStore.viewMode === 'account' ? mailStore.activeAccountId : null,
            document.hasFocus()
          );

          cleanupTauriEvents = await listenDesktopSyncEvents(
            (updatedAccount) => {
              const idx = mailStore.accounts.findIndex((a) => a.id === updatedAccount.id);
              if (idx >= 0) {
                mailStore.accounts[idx] = {
                  ...mailStore.accounts[idx],
                  ...updatedAccount,
                  tabOrder: mailStore.accounts[idx].tabOrder
                };
              }
            },
            (delta) => {
              mailStore.applySyncDelta(delta);
            },
            (newMail) => {
              mailStore.pushNewMailNotification(newMail);
            },
            (removedAccountId) => {
              mailStore.applyAccountRemovedLocally(removedAccountId);
            },
            (wokeEmailId) => {
              delete mailStore.snoozedEmailIds[wokeEmailId];
            }
          );

          if (persistedAccounts.length > 0) {
            void syncAllAccounts().catch(() => {});
          }
        }
      } catch {
        // Keep default status if backend unavailable
      }
    })();

    return () => {
      cleanupMedia?.();
      cleanupFocus?.();
      cleanupTauriEvents?.();
    };
  });

  function handleKeydown(e: KeyboardEvent) {
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') {
      e.preventDefault();
      mailStore.searchOpen = true;
      return;
    }

    const tag = (e.target as HTMLElement | null)?.tagName;
    if (tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT') return;

    if (e.key === '/') {
      e.preventDefault();
      mailStore.searchOpen = true;
    } else if (e.key === 'c' && !e.ctrlKey && !e.metaKey) {
      e.preventDefault();
      mailStore.openComposeNew();
    } else if (e.key === 'u' && !e.ctrlKey && !e.metaKey) {
      e.preventDefault();
      mailStore.selectUnifiedInbox();
    } else if (e.key === 'Escape') {
      mailStore.showAccountModal = false;
      mailStore.showNotifications = false;
      mailStore.searchOpen = false;
      mailStore.closeCompose();
    }
  }
</script>

<svelte:window onkeydown={handleKeydown} />

<div class="h-screen w-screen flex flex-col bg-[var(--um-bg-app)] text-[var(--um-text-primary)] overflow-hidden transition-colors">
  <TopBar />

  <div class="flex-1 flex min-h-0 overflow-hidden">
    <Sidebar />

    {#if mailStore.showSettings}
      <SettingsView />
    {:else}
      <EmailList />
      <ReadingPanel />
    {/if}
  </div>

  {#if mailStore.compose.isOpen}
    <ComposeModal />
  {/if}
  {#if mailStore.showAccountModal}
    <AccountModal />
  {/if}

  {#if mailStore.toastMessage}
    <div
      role="status"
      class="fixed bottom-4 right-4 z-50 px-4 py-2.5 rounded-lg bg-[var(--um-bg-elevated)] border border-[var(--um-border-strong)] text-xs font-medium text-[var(--um-text-primary)]"
      style="box-shadow: var(--um-shadow-popover);"
    >
      {mailStore.toastMessage}
    </div>
  {/if}
</div>
