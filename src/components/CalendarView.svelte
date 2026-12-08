<script>
  import { store } from '$lib/store.svelte.js';
  import Segmented from './ui/Segmented.svelte';
  import ProviderIcon from './ui/ProviderIcon.svelte';
  import {
    Calendar,
    Check,
    ChevronLeft,
    ChevronRight,
    Clock,
    ExternalLink,
    KeyRound,
    MapPin,
    Plus,
    RefreshCw,
    Trash2,
    Users,
    Video,
    X
  } from 'lucide-svelte';

  const VIEW_OPTIONS = [
    { value: 'month', label: 'Month' },
    { value: 'week', label: 'Week' },
    { value: 'day', label: 'Day' },
    { value: 'agenda', label: 'Agenda' }
  ];

  const DAYS_SHORT = ['Sun', 'Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat'];
  const HOURS = Array.from({ length: 24 }, (_, i) => i);

  // Modal state for Create / Edit / Inspect
  let modalOpen = $state(false);
  let editingId = $state(null);
  let editingEvent = $state(null);
  let formAccountId = $state('');
  let formTitle = $state('');
  let formDate = $state('');
  let formStartTime = $state('09:00');
  let formEndTime = $state('10:00');
  let formAllDay = $state(false);
  let formLocation = $state('');
  let formAttendees = $state('');
  let formDescription = $state('');
  let saving = $state(false);
  let deleting = $state(false);
  let formError = $state('');
  let authorizingId = $state(null);

  $effect(() => {
    const draft = store.calendarDraft;
    if (draft) {
      store.calendarDraft = null;
      const tomorrow = new Date();
      tomorrow.setDate(tomorrow.getDate() + 1);
      editingId = null;
      editingEvent = null;
      formAccountId = draft.accountId || store.accounts[0]?.id || '';
      formTitle = draft.title || '';
      formDate = toLocalDateStr(tomorrow);
      formStartTime = '10:00';
      formEndTime = '10:30';
      formAllDay = false;
      formLocation = '';
      formAttendees = draft.attendees || '';
      formDescription = draft.description || '';
      formError = '';
      modalOpen = true;
    }
  });

  const anchorDate = $derived(new Date(store.calendarAnchorMs));

  const visibleEvents = $derived(
    (store.calendarEvents || []).filter((e) => !store.calendarHiddenAccounts[e.accountId])
  );

  const reconnectAccounts = $derived.by(() => {
    const map = new Map();
    for (const s of store.calendarSyncStatuses || []) {
      if (s.needsReconnect) map.set(s.accountId, s);
    }
    return map;
  });

  const errorAccounts = $derived.by(() => {
    const out = [];
    for (const s of store.calendarSyncStatuses || []) {
      if (!s.ok && !s.needsReconnect && s.error) out.push(s);
    }
    return out;
  });

  const periodTitle = $derived.by(() => {
    const d = anchorDate;
    if (store.calendarView === 'day') {
      return d.toLocaleDateString(undefined, {
        weekday: 'long',
        month: 'long',
        day: 'numeric',
        year: 'numeric'
      });
    }
    if (store.calendarView === 'week') {
      const start = startOfWeek(d);
      const end = new Date(start);
      end.setDate(start.getDate() + 6);
      const sm = start.toLocaleDateString(undefined, { month: 'short', day: 'numeric' });
      const em = end.toLocaleDateString(undefined, {
        month: 'short',
        day: 'numeric',
        year: 'numeric'
      });
      return `${sm} - ${em}`;
    }
    return d.toLocaleDateString(undefined, { month: 'long', year: 'numeric' });
  });

  function startOfWeek(d) {
    const copy = new Date(d.getFullYear(), d.getMonth(), d.getDate());
    copy.setDate(copy.getDate() - copy.getDay());
    return copy;
  }

  function sameDay(a, b) {
    return (
      a.getFullYear() === b.getFullYear() &&
      a.getMonth() === b.getMonth() &&
      a.getDate() === b.getDate()
    );
  }

  function toLocalDateStr(d) {
    const y = d.getFullYear();
    const m = String(d.getMonth() + 1).padStart(2, '0');
    const day = String(d.getDate()).padStart(2, '0');
    return `${y}-${m}-${day}`;
  }

  function toLocalTimeStr(d) {
    return `${String(d.getHours()).padStart(2, '0')}:${String(d.getMinutes()).padStart(2, '0')}`;
  }

  function formatHourLabel(h) {
    if (h === 0) return '12 AM';
    if (h < 12) return `${h} AM`;
    if (h === 12) return '12 PM';
    return `${h - 12} PM`;
  }

  function formatEventTime(ev) {
    if (ev.allDay) return 'All day';
    const s = new Date(ev.startMs);
    const e = new Date(ev.endMs);
    const opts = { hour: 'numeric', minute: '2-digit' };
    return `${s.toLocaleTimeString(undefined, opts)} - ${e.toLocaleTimeString(undefined, opts)}`;
  }

  const monthCells = $derived.by(() => {
    const d = anchorDate;
    const first = new Date(d.getFullYear(), d.getMonth(), 1);
    const gridStart = startOfWeek(first);
    const cells = [];
    for (let i = 0; i < 42; i++) {
      const cellDate = new Date(gridStart);
      cellDate.setDate(gridStart.getDate() + i);
      const dayStart = new Date(cellDate.getFullYear(), cellDate.getMonth(), cellDate.getDate()).getTime();
      const dayEnd = dayStart + 86_399_999;
      const dayEvents = visibleEvents.filter((ev) => ev.endMs >= dayStart && ev.startMs <= dayEnd);
      cells.push({
        date: cellDate,
        key: toLocalDateStr(cellDate),
        inMonth: cellDate.getMonth() === d.getMonth(),
        isToday: sameDay(cellDate, new Date()),
        events: dayEvents
      });
    }
    return cells;
  });

  const weekDays = $derived.by(() => {
    const start = startOfWeek(anchorDate);
    return Array.from({ length: 7 }, (_, i) => {
      const date = new Date(start);
      date.setDate(start.getDate() + i);
      const dayStart = new Date(date.getFullYear(), date.getMonth(), date.getDate()).getTime();
      const dayEnd = dayStart + 86_399_999;
      const dayEvents = visibleEvents.filter((ev) => ev.endMs >= dayStart && ev.startMs <= dayEnd);
      return {
        date,
        key: toLocalDateStr(date),
        isToday: sameDay(date, new Date()),
        allDay: dayEvents.filter((e) => e.allDay),
        timed: dayEvents.filter((e) => !e.allDay)
      };
    });
  });

  const activeDayBundle = $derived.by(() => {
    const date = new Date(anchorDate.getFullYear(), anchorDate.getMonth(), anchorDate.getDate());
    const dayStart = date.getTime();
    const dayEnd = dayStart + 86_399_999;
    const dayEvents = visibleEvents.filter((ev) => ev.endMs >= dayStart && ev.startMs <= dayEnd);
    return {
      date,
      key: toLocalDateStr(date),
      isToday: sameDay(date, new Date()),
      allDay: dayEvents.filter((e) => e.allDay),
      timed: dayEvents.filter((e) => !e.allDay)
    };
  });

  const agendaGroups = $derived.by(() => {
    const startOfToday = new Date();
    startOfToday.setHours(0, 0, 0, 0);
    const cutoff = startOfToday.getTime() - 86_400_000;
    const upcoming = visibleEvents
      .filter((e) => e.endMs >= cutoff)
      .sort((a, b) => a.startMs - b.startMs);
    const groups = [];
    for (const ev of upcoming) {
      const d = new Date(ev.startMs);
      const key = toLocalDateStr(d);
      let g = groups.find((x) => x.key === key);
      if (!g) {
        g = {
          key,
          date: d,
          isToday: sameDay(d, new Date()),
          label: d.toLocaleDateString(undefined, {
            weekday: 'long',
            month: 'short',
            day: 'numeric'
          }),
          events: []
        };
        groups.push(g);
      }
      g.events.push(ev);
    }
    return groups;
  });

  function stepPeriod(dir) {
    const d = new Date(store.calendarAnchorMs);
    if (store.calendarView === 'day') d.setDate(d.getDate() + dir);
    else if (store.calendarView === 'week') d.setDate(d.getDate() + dir * 7);
    else d.setMonth(d.getMonth() + dir);
    store.calendarAnchorMs = d.getTime();
    void store.fetchCalendarEvents();
  }

  function jumpToday() {
    store.calendarAnchorMs = Date.now();
    void store.fetchCalendarEvents();
  }

  function openNewEvent(dateObj = new Date(), hour = 9) {
    editingId = null;
    editingEvent = null;
    formAccountId = store.accounts[0]?.id || '';
    formTitle = '';
    formDate = toLocalDateStr(dateObj);
    formStartTime = `${String(hour).padStart(2, '0')}:00`;
    formEndTime = `${String((hour + 1) % 24).padStart(2, '0')}:00`;
    formAllDay = false;
    formLocation = '';
    formAttendees = '';
    formDescription = '';
    formError = '';
    modalOpen = true;
  }

  function openEditEvent(ev) {
    editingId = ev.id;
    editingEvent = ev;
    formAccountId = ev.accountId;
    formTitle = ev.title || '';
    const s = new Date(ev.startMs);
    const e = new Date(ev.endMs);
    formDate = toLocalDateStr(s);
    formStartTime = toLocalTimeStr(s);
    formEndTime = toLocalTimeStr(e);
    formAllDay = Boolean(ev.allDay);
    formLocation = ev.location || '';
    formAttendees = (ev.attendees || []).map((a) => a.email).join(', ');
    formDescription = ev.description || '';
    formError = '';
    modalOpen = true;
  }

  async function handleSaveEvent(e) {
    e?.preventDefault();
    if (!formTitle.trim()) {
      formError = 'Title is required';
      return;
    }
    if (!formAccountId) {
      formError = 'Pick an account';
      return;
    }
    saving = true;
    formError = '';
    try {
      let startMs;
      let endMs;
      if (formAllDay) {
        const s = new Date(`${formDate}T00:00:00`);
        startMs = s.getTime();
        endMs = startMs + 86_399_000;
      } else {
        startMs = new Date(`${formDate}T${formStartTime || '09:00'}:00`).getTime();
        endMs = new Date(`${formDate}T${formEndTime || '10:00'}:00`).getTime();
        if (endMs <= startMs) endMs = startMs + 3_600_000;
      }
      const attendees = formAttendees
        .split(/[,;\s]+/)
        .map((s) => s.trim())
        .filter((s) => s.includes('@'));

      const payload = {
        accountId: formAccountId,
        title: formTitle.trim(),
        description: formDescription.trim(),
        location: formLocation.trim(),
        startMs,
        endMs,
        allDay: formAllDay,
        attendees
      };
      if (editingId) {
        await store.updateCalendarEvent(editingId, payload);
      } else {
        await store.createCalendarEvent(payload);
      }
      modalOpen = false;
    } catch (err) {
      formError = err.message || String(err);
    } finally {
      saving = false;
    }
  }

  async function handleDeleteEvent() {
    if (!editingId) return;
    deleting = true;
    try {
      await store.deleteCalendarEvent(editingId);
      modalOpen = false;
    } catch (err) {
      formError = err.message || String(err);
    } finally {
      deleting = false;
    }
  }

  async function handleRsvp(ev, resp) {
    try {
      await store.rsvpCalendarEvent(ev.id, resp);
      if (editingEvent && editingEvent.id === ev.id) {
        editingEvent = { ...editingEvent, responseStatus: resp };
      }
    } catch (err) {
      store.showToast(err.message || String(err));
    }
  }

  async function handleEnableCalendar(accountId) {
    authorizingId = accountId;
    try {
      await store.connectCalendarOAuth(accountId);
    } finally {
      authorizingId = null;
    }
  }

  function eventBlockStyle(ev) {
    const s = new Date(ev.startMs);
    const e = new Date(ev.endMs);
    const startMins = s.getHours() * 60 + s.getMinutes();
    const durMins = Math.max(30, (e.getTime() - s.getTime()) / 60_000);
    const topPx = (startMins / 60) * 56;
    const heightPx = Math.max(24, (durMins / 60) * 56);
    return `top: ${topPx}px; height: ${heightPx}px; border-left: 3px solid ${ev.accountColor || '#CFA867'};`;
  }
</script>

<section class="glass flex-1 min-w-0 rounded-[24px] overflow-hidden flex flex-col">
  <!-- Calendar Header -->
  <div class="flex flex-wrap items-center gap-3 px-5 py-3.5 border-b border-line">
    <div class="flex items-center gap-2">
      <div class="flex items-center gap-1 rounded-full border border-line-2 bg-bg/60 p-0.5">
        <button
          type="button"
          onclick={() => stepPeriod(-1)}
          aria-label="Previous period"
          class="flex size-7 items-center justify-center rounded-full text-fg-2 hover:bg-[var(--g-ghost-hover)] hover:text-fg cursor-pointer"
        >
          <ChevronLeft class="size-4" />
        </button>
        <button
          type="button"
          onclick={jumpToday}
          class="px-2.5 h-7 rounded-full text-[12px] font-medium text-fg hover:bg-[var(--g-ghost-hover)] cursor-pointer"
        >
          Today
        </button>
        <button
          type="button"
          onclick={() => stepPeriod(1)}
          aria-label="Next period"
          class="flex size-7 items-center justify-center rounded-full text-fg-2 hover:bg-[var(--g-ghost-hover)] hover:text-fg cursor-pointer"
        >
          <ChevronRight class="size-4" />
        </button>
      </div>
      <h2 class="text-[18px] font-semibold tracking-tight text-fg ml-1">{periodTitle}</h2>
    </div>

    <div class="ml-auto flex items-center gap-2.5">
      <Segmented
        options={VIEW_OPTIONS}
        value={store.calendarView}
        onchange={(v) => {
          store.calendarView = v;
        }}
      />
      <button
        type="button"
        onclick={() => store.syncCalendars()}
        disabled={store.calendarSyncing}
        class="inline-flex h-8 items-center gap-1.5 rounded-full border border-line-2 bg-bg/70 px-3 text-[12px] font-medium text-fg-2 hover:text-fg hover:bg-[var(--g-ghost-hover)] cursor-pointer disabled:opacity-50"
      >
        <RefreshCw class="size-3.5 {store.calendarSyncing ? 'animate-spin' : ''}" />
        <span>{store.calendarSyncing ? 'Syncing' : 'Sync'}</span>
      </button>
      <button
        type="button"
        onclick={() => openNewEvent(anchorDate, 10)}
        class="inline-flex h-8 items-center gap-1.5 rounded-full bg-fg text-bg px-3.5 text-[12px] font-semibold hover:opacity-90 cursor-pointer shadow-sm"
      >
        <Plus class="size-3.5" />
        <span>New Event</span>
      </button>
    </div>
  </div>

  <!-- Account Filter & 1-Click Calendar Permission Strip -->
  <div class="flex flex-wrap items-center gap-2 px-5 py-2.5 border-b border-line bg-bg/30">
    <span class="text-[11px] font-medium uppercase tracking-wider text-fg-3 mr-1">Calendars</span>
    {#each store.accounts as acc (acc.id)}
      {@const hidden = Boolean(store.calendarHiddenAccounts[acc.id])}
      {@const needsAuth = reconnectAccounts.has(acc.id)}
      <div class="inline-flex items-center rounded-full border border-line-2 bg-bg/70 overflow-hidden">
        <button
          type="button"
          onclick={() => store.toggleCalendarAccount(acc.id)}
          class="inline-flex items-center gap-1.5 px-2.5 py-1 text-[11.5px] font-medium transition-opacity cursor-pointer {hidden ? 'opacity-40 line-through' : 'text-fg'}"
          title={acc.email}
        >
          <span class="size-2 rounded-full shrink-0" style={`background:${acc.color || '#CFA867'}`}></span>
          <span class="max-w-[140px] truncate">{acc.customLabel || acc.email}</span>
        </button>
        {#if needsAuth}
          <button
            type="button"
            onclick={() => handleEnableCalendar(acc.id)}
            disabled={authorizingId === acc.id}
            class="inline-flex items-center gap-1 border-l border-line-2 bg-[#CFA867]/15 px-2 py-1 text-[11px] font-semibold text-[#b07a00] dark:text-[#CFA867] hover:bg-[#CFA867]/25 cursor-pointer"
          >
            <KeyRound class="size-3" />
            <span>{authorizingId === acc.id ? 'Opening...' : 'Enable'}</span>
          </button>
        {/if}
      </div>
    {/each}
    {#if errorAccounts.length > 0}
      <span class="ml-auto text-[11.5px] text-amber-600 dark:text-amber-400 truncate max-w-[420px]" title={errorAccounts.map((e) => `${e.email}: ${e.error}`).join(' | ')}>
        {errorAccounts[0].email}: {errorAccounts[0].error}
      </span>
    {/if}
  </div>

  <!-- Calendar Canvas -->
  <div class="flex-1 min-h-0 overflow-auto">
    {#if store.calendarView === 'month'}
      <div class="h-full min-h-[560px] flex flex-col">
        <div class="grid grid-cols-7 border-b border-line bg-bg/25">
          {#each DAYS_SHORT as dayName}
            <div class="px-3 py-2 text-[11px] font-semibold uppercase tracking-wider text-fg-3">
              {dayName}
            </div>
          {/each}
        </div>
        <div class="flex-1 grid grid-cols-7 grid-rows-6">
          {#each monthCells as cell (cell.key)}
            <div
              role="button"
              tabindex="0"
              onclick={() => openNewEvent(cell.date, 10)}
              onkeydown={(e) => {
                if (e.key === 'Enter') openNewEvent(cell.date, 10);
              }}
              class="border-r border-b border-line/70 p-1.5 flex flex-col gap-1 transition-colors hover:bg-[var(--g-ghost-hover)] cursor-pointer overflow-hidden {cell.inMonth
                ? ''
                : 'opacity-45 bg-bg/20'}"
            >
              <div class="flex items-center justify-between px-1">
                <span
                  class="inline-flex size-6 items-center justify-center rounded-full text-[12px] font-medium tabular-nums {cell.isToday
                    ? 'bg-fg text-bg font-semibold'
                    : 'text-fg-2'}"
                >
                  {cell.date.getDate()}
                </span>
                {#if cell.events.length > 3}
                  <span class="text-[10px] font-mono text-fg-3">+{cell.events.length - 3}</span>
                {/if}
              </div>
              <div class="space-y-1 min-w-0">
                {#each cell.events.slice(0, 3) as ev (ev.id)}
                  <button
                    type="button"
                    onclick={(e) => {
                      e.stopPropagation();
                      openEditEvent(ev);
                    }}
                    class="w-full text-left truncate rounded-md px-1.5 py-0.5 text-[11px] font-medium bg-bg/80 border border-line/80 text-fg hover:border-line-2 cursor-pointer flex items-center gap-1"
                    style={`border-left: 3px solid ${ev.accountColor || '#CFA867'};`}
                  >
                    {#if !ev.allDay}
                      <span class="text-[10px] text-fg-3 tabular-nums shrink-0">
                        {new Date(ev.startMs).toLocaleTimeString(undefined, { hour: 'numeric', minute: '2-digit' })}
                      </span>
                    {/if}
                    <span class="truncate">{ev.title}</span>
                  </button>
                {/each}
              </div>
            </div>
          {/each}
        </div>
      </div>

    {:else if store.calendarView === 'week'}
      <div class="min-w-[760px] flex flex-col">
        <!-- Sticky day headers -->
        <div class="sticky top-0 z-20 grid grid-cols-[64px_repeat(7,1fr)] border-b border-line bg-bg/90 backdrop-blur-md">
          <div class="p-2 text-[10px] font-mono text-fg-3 text-right pr-3 pt-3">UTC{new Date().getTimezoneOffset() <= 0 ? '+' : '-'}{Math.abs(new Date().getTimezoneOffset() / 60)}</div>
          {#each weekDays as wd (wd.key)}
            <div class="px-2.5 py-2 border-l border-line/70 flex flex-col gap-1">
              <div class="flex items-center gap-1.5">
                <span class="text-[11px] font-medium text-fg-3">{DAYS_SHORT[wd.date.getDay()]}</span>
                <span
                  class="inline-flex size-6 items-center justify-center rounded-full text-[12px] font-semibold tabular-nums {wd.isToday
                    ? 'bg-fg text-bg'
                    : 'text-fg'}"
                >
                  {wd.date.getDate()}
                </span>
              </div>
              {#if wd.allDay.length > 0}
                <div class="space-y-0.5">
                  {#each wd.allDay as ev (ev.id)}
                    <button
                      type="button"
                      onclick={() => openEditEvent(ev)}
                      class="w-full truncate rounded px-1.5 py-0.5 text-left text-[10.5px] font-medium bg-bg border border-line-2 text-fg cursor-pointer"
                      style={`border-left: 3px solid ${ev.accountColor || '#CFA867'};`}
                    >
                      {ev.title}
                    </button>
                  {/each}
                </div>
              {/if}
            </div>
          {/each}
        </div>

        <!-- 24h grid -->
        <div class="grid grid-cols-[64px_repeat(7,1fr)] relative">
          <div class="flex flex-col">
            {#each HOURS as h}
              <div class="h-14 pr-2.5 pt-1 text-right text-[10.5px] font-mono text-fg-3 tabular-nums border-b border-line/40">
                {formatHourLabel(h)}
              </div>
            {/each}
          </div>
          {#each weekDays as wd (wd.key)}
            <div class="relative border-l border-line/70">
              {#each HOURS as h}
                <button
                  type="button"
                  onclick={() => openNewEvent(wd.date, h)}
                  aria-label={`New event at ${formatHourLabel(h)}`}
                  class="block w-full h-14 border-b border-line/40 hover:bg-[var(--g-ghost-hover)] cursor-pointer"
                ></button>
              {/each}
              {#each wd.timed as ev (ev.id)}
                <button
                  type="button"
                  onclick={(e) => {
                    e.stopPropagation();
                    openEditEvent(ev);
                  }}
                  style={eventBlockStyle(ev)}
                  class="absolute left-1 right-1 z-10 overflow-hidden rounded-lg bg-bg/95 border border-line-2 px-2 py-1 text-left shadow-sm hover:z-20 cursor-pointer"
                >
                  <p class="truncate text-[11.5px] font-semibold text-fg leading-tight">{ev.title}</p>
                  <p class="truncate text-[10px] text-fg-3 tabular-nums">{formatEventTime(ev)}</p>
                </button>
              {/each}
            </div>
          {/each}
        </div>
      </div>

    {:else if store.calendarView === 'day'}
      <div class="grid grid-cols-1 lg:grid-cols-[1fr_340px] h-full min-h-[540px]">
        <div class="overflow-y-auto border-r border-line">
          {#if activeDayBundle.allDay.length > 0}
            <div class="px-5 py-2.5 border-b border-line flex flex-wrap gap-2 bg-bg/25">
              <span class="text-[11px] font-medium text-fg-3 self-center">All day</span>
              {#each activeDayBundle.allDay as ev (ev.id)}
                <button
                  type="button"
                  onclick={() => openEditEvent(ev)}
                  class="rounded-lg bg-bg border border-line-2 px-2.5 py-1 text-[12px] font-medium text-fg cursor-pointer"
                  style={`border-left: 3px solid ${ev.accountColor || '#CFA867'};`}
                >
                  {ev.title}
                </button>
              {/each}
            </div>
          {/if}
          <div class="grid grid-cols-[68px_1fr] relative">
            <div>
              {#each HOURS as h}
                <div class="h-14 pr-3 pt-1 text-right text-[11px] font-mono text-fg-3 border-b border-line/40">
                  {formatHourLabel(h)}
                </div>
              {/each}
            </div>
            <div class="relative border-l border-line/70">
              {#each HOURS as h}
                <button
                  type="button"
                  onclick={() => openNewEvent(activeDayBundle.date, h)}
                  aria-label={`Schedule at ${formatHourLabel(h)}`}
                  class="block w-full h-14 border-b border-line/40 hover:bg-[var(--g-ghost-hover)] cursor-pointer"
                ></button>
              {/each}
              {#each activeDayBundle.timed as ev (ev.id)}
                <button
                  type="button"
                  onclick={(e) => {
                    e.stopPropagation();
                    openEditEvent(ev);
                  }}
                  style={eventBlockStyle(ev)}
                  class="absolute left-2 right-3 z-10 overflow-hidden rounded-xl bg-bg/95 border border-line-2 px-3 py-1.5 text-left shadow-sm cursor-pointer"
                >
                  <div class="flex items-center justify-between gap-2">
                    <p class="truncate text-[13px] font-semibold text-fg">{ev.title}</p>
                    <span class="text-[11px] text-fg-3 shrink-0">{ev.accountLabel || ev.accountEmail}</span>
                  </div>
                  <p class="text-[11px] text-fg-3 tabular-nums">{formatEventTime(ev)}{ev.location ? ` · ${ev.location}` : ''}</p>
                </button>
              {/each}
            </div>
          </div>
        </div>

        <!-- Day Summary Side Panel -->
        <div class="p-5 overflow-y-auto space-y-3 bg-bg/20">
          <div class="flex items-center justify-between">
            <h3 class="text-[13px] font-semibold text-fg">Schedule ({activeDayBundle.allDay.length + activeDayBundle.timed.length})</h3>
            <button
              type="button"
              onclick={() => openNewEvent(activeDayBundle.date, 10)}
              class="text-[12px] font-medium text-fg-2 hover:text-fg cursor-pointer"
            >
              + Add
            </button>
          </div>
          {#if activeDayBundle.allDay.length + activeDayBundle.timed.length === 0}
            <div class="rounded-2xl border border-dashed border-line-2 p-6 text-center">
              <Calendar class="size-7 text-fg-3 mx-auto mb-2" />
              <p class="text-[13px] font-medium text-fg">Clear schedule</p>
              <p class="text-[12px] text-fg-3 mt-1">Click any time slot to create an event on any of your connected accounts.</p>
            </div>
          {:else}
            {#each [...activeDayBundle.allDay, ...activeDayBundle.timed] as ev (ev.id)}
              <div
                class="card rounded-2xl p-3.5 border border-line-2 bg-bg/80 space-y-2"
                style={`border-left: 3px solid ${ev.accountColor || '#CFA867'};`}
              >
                <div class="flex items-start justify-between gap-2">
                  <button type="button" onclick={() => openEditEvent(ev)} class="text-left font-semibold text-[13.5px] text-fg hover:underline cursor-pointer">
                    {ev.title}
                  </button>
                  <span class="text-[10.5px] font-mono text-fg-3 shrink-0">{ev.accountLabel}</span>
                </div>
                <div class="flex items-center gap-1.5 text-[11.5px] text-fg-2">
                  <Clock class="size-3.5 text-fg-3" />
                  <span>{formatEventTime(ev)}</span>
                </div>
                {#if ev.location}
                  <div class="flex items-center gap-1.5 text-[11.5px] text-fg-2">
                    <MapPin class="size-3.5 text-fg-3" />
                    <span class="truncate">{ev.location}</span>
                  </div>
                {/if}
                {#if ev.meetingUrl}
                  <a
                    href={ev.meetingUrl}
                    target="_blank"
                    rel="noopener noreferrer"
                    class="inline-flex items-center gap-1.5 rounded-full bg-fg text-bg px-3 py-1 text-[11.5px] font-semibold hover:opacity-90"
                  >
                    <Video class="size-3.5" />
                    <span>Join meeting</span>
                  </a>
                {/if}
              </div>
            {/each}
          {/if}
        </div>
      </div>

    {:else}
      <!-- Agenda View -->
      <div class="max-w-4xl mx-auto p-6 space-y-6">
        {#if agendaGroups.length === 0}
          <div class="rounded-3xl border border-dashed border-line-2 p-12 text-center bg-bg/30">
            <Calendar class="size-10 text-fg-3 mx-auto mb-3" />
            <h3 class="text-[16px] font-semibold text-fg">No upcoming events in this window</h3>
            <p class="text-[13px] text-fg-3 mt-1.5 max-w-md mx-auto">
              Click <strong>Sync</strong> above to pull events from Google, Outlook, and Zoho, or click <strong>Enable</strong> on any account that needs calendar permission.
            </p>
            <button
              type="button"
              onclick={() => openNewEvent(new Date(), 10)}
              class="mt-4 inline-flex items-center gap-1.5 rounded-full bg-fg text-bg px-4 py-2 text-[12.5px] font-semibold hover:opacity-90 cursor-pointer"
            >
              <Plus class="size-4" />
              <span>Create first event</span>
            </button>
          </div>
        {:else}
          {#each agendaGroups as grp (grp.key)}
            <div class="space-y-2.5">
              <div class="flex items-center gap-2">
                <h3 class="text-[13px] font-semibold text-fg">{grp.label}</h3>
                {#if grp.isToday}
                  <span class="rounded-full bg-fg text-bg px-2 py-0.5 text-[10px] font-semibold uppercase tracking-wide">Today</span>
                {/if}
              </div>
              <div class="space-y-2">
                {#each grp.events as ev (ev.id)}
                  <div
                    class="card rounded-2xl border border-line-2 bg-bg/75 px-4 py-3 flex flex-wrap items-center gap-4 hover:border-fg/30 transition-colors"
                    style={`border-left: 4px solid ${ev.accountColor || '#CFA867'};`}
                  >
                    <div class="w-36 shrink-0">
                      <p class="text-[12.5px] font-semibold text-fg tabular-nums">{formatEventTime(ev)}</p>
                      <p class="text-[11px] text-fg-3 truncate">{ev.accountLabel || ev.accountEmail}</p>
                    </div>
                    <div class="flex-1 min-w-[200px]">
                      <button
                        type="button"
                        onclick={() => openEditEvent(ev)}
                        class="text-left text-[14px] font-semibold text-fg hover:underline cursor-pointer"
                      >
                        {ev.title}
                      </button>
                      {#if ev.location}
                        <p class="text-[12px] text-fg-3 flex items-center gap-1 mt-0.5">
                          <MapPin class="size-3" />
                          <span class="truncate">{ev.location}</span>
                        </p>
                      {/if}
                    </div>
                    <div class="flex items-center gap-1.5">
                      {#if ev.meetingUrl}
                        <a
                          href={ev.meetingUrl}
                          target="_blank"
                          rel="noopener noreferrer"
                          class="inline-flex items-center gap-1 rounded-full bg-fg text-bg px-3 py-1 text-[11.5px] font-semibold hover:opacity-90"
                        >
                          <Video class="size-3.5" />
                          <span>Join</span>
                        </a>
                      {/if}
                      <button
                        type="button"
                        onclick={() => handleRsvp(ev, 'accepted')}
                        class="rounded-full border px-2.5 py-1 text-[11px] font-medium cursor-pointer {ev.responseStatus === 'accepted'
                          ? 'border-emerald-500/50 bg-emerald-500/15 text-emerald-600 dark:text-emerald-400'
                          : 'border-line-2 text-fg-2 hover:text-fg'}"
                      >
                        Yes
                      </button>
                      <button
                        type="button"
                        onclick={() => handleRsvp(ev, 'tentative')}
                        class="rounded-full border px-2.5 py-1 text-[11px] font-medium cursor-pointer {ev.responseStatus === 'tentative'
                          ? 'border-amber-500/50 bg-amber-500/15 text-amber-600 dark:text-amber-400'
                          : 'border-line-2 text-fg-2 hover:text-fg'}"
                      >
                        Maybe
                      </button>
                      <button
                        type="button"
                        onclick={() => handleRsvp(ev, 'declined')}
                        class="rounded-full border px-2.5 py-1 text-[11px] font-medium cursor-pointer {ev.responseStatus === 'declined'
                          ? 'border-rose-500/50 bg-rose-500/15 text-rose-600 dark:text-rose-400'
                          : 'border-line-2 text-fg-2 hover:text-fg'}"
                      >
                        No
                      </button>
                    </div>
                  </div>
                {/each}
              </div>
            </div>
          {/each}
        {/if}
      </div>
    {/if}
  </div>
</section>

<!-- Create / Edit Event Modal -->
{#if modalOpen}
  <div
    role="dialog"
    aria-modal="true"
    aria-label={editingId ? 'Edit event' : 'New calendar event'}
    class="fixed inset-0 z-50 flex items-center justify-center bg-black/45 backdrop-blur-sm p-4"
  >
    <form
      onsubmit={handleSaveEvent}
      class="glass w-full max-w-lg rounded-[26px] border border-line-2 bg-bg/95 p-6 shadow-2xl space-y-4"
    >
      <div class="flex items-center justify-between">
        <div class="flex items-center gap-2">
          <Calendar class="size-4 text-fg-2" />
          <h3 class="text-[16px] font-semibold text-fg">{editingId ? 'Edit Event' : 'New Calendar Event'}</h3>
        </div>
        <button
          type="button"
          onclick={() => (modalOpen = false)}
          class="flex size-8 items-center justify-center rounded-full text-fg-3 hover:bg-[var(--g-ghost-hover)] hover:text-fg cursor-pointer"
        >
          <X class="size-4" />
        </button>
      </div>

      {#if formError}
        <div class="rounded-xl border border-rose-500/30 bg-rose-500/10 px-3.5 py-2 text-[12px] text-rose-600 dark:text-rose-300">
          {formError}
        </div>
      {/if}

      <div class="space-y-3">
        <div>
          <label class="block text-[11.5px] font-medium text-fg-3 mb-1" for="cal-account">Calendar account</label>
          <select
            id="cal-account"
            bind:value={formAccountId}
            disabled={Boolean(editingId)}
            class="w-full h-9 rounded-xl border border-line-2 bg-bg px-3 text-[13px] text-fg focus:outline-none focus:border-fg/50 disabled:opacity-60"
          >
            {#each store.accounts as acc (acc.id)}
              <option value={acc.id}>{acc.customLabel || acc.email} ({acc.email})</option>
            {/each}
          </select>
        </div>

        <div>
          <label class="block text-[11.5px] font-medium text-fg-3 mb-1" for="cal-title">Title</label>
          <input
            id="cal-title"
            type="text"
            bind:value={formTitle}
            placeholder="Strategy call, Demo review, Team sync..."
            required
            class="w-full h-10 rounded-xl border border-line-2 bg-bg px-3.5 text-[13.5px] text-fg placeholder:text-fg-3 focus:outline-none focus:border-fg/50"
          />
        </div>

        <div class="grid grid-cols-3 gap-2.5">
          <div>
            <label class="block text-[11.5px] font-medium text-fg-3 mb-1" for="cal-date">Date</label>
            <input
              id="cal-date"
              type="date"
              bind:value={formDate}
              required
              class="w-full h-9 rounded-xl border border-line-2 bg-bg px-2.5 text-[12.5px] text-fg"
            />
          </div>
          {#if !formAllDay}
            <div>
              <label class="block text-[11.5px] font-medium text-fg-3 mb-1" for="cal-start">Start</label>
              <input
                id="cal-start"
                type="time"
                bind:value={formStartTime}
                class="w-full h-9 rounded-xl border border-line-2 bg-bg px-2.5 text-[12.5px] text-fg"
              />
            </div>
            <div>
              <label class="block text-[11.5px] font-medium text-fg-3 mb-1" for="cal-end">End</label>
              <input
                id="cal-end"
                type="time"
                bind:value={formEndTime}
                class="w-full h-9 rounded-xl border border-line-2 bg-bg px-2.5 text-[12.5px] text-fg"
              />
            </div>
          {/if}
        </div>

        <label class="inline-flex items-center gap-2 text-[12.5px] text-fg-2 cursor-pointer select-none">
          <input type="checkbox" bind:checked={formAllDay} class="rounded border-line-2" />
          <span>All-day event</span>
        </label>

        <div class="grid grid-cols-2 gap-2.5">
          <div>
            <label class="block text-[11.5px] font-medium text-fg-3 mb-1" for="cal-loc">Location / Room</label>
            <input
              id="cal-loc"
              type="text"
              bind:value={formLocation}
              placeholder="Google Meet, Office..."
              class="w-full h-9 rounded-xl border border-line-2 bg-bg px-3 text-[12.5px] text-fg placeholder:text-fg-3"
            />
          </div>
          <div>
            <label class="block text-[11.5px] font-medium text-fg-3 mb-1" for="cal-att">Attendees (emails)</label>
            <input
              id="cal-att"
              type="text"
              bind:value={formAttendees}
              placeholder="name@company.com, ..."
              class="w-full h-9 rounded-xl border border-line-2 bg-bg px-3 text-[12.5px] text-fg placeholder:text-fg-3"
            />
          </div>
        </div>

        <div>
          <label class="block text-[11.5px] font-medium text-fg-3 mb-1" for="cal-desc">Notes</label>
          <textarea
            id="cal-desc"
            rows="3"
            bind:value={formDescription}
            placeholder="Agenda or meeting notes..."
            class="w-full rounded-xl border border-line-2 bg-bg px-3 py-2 text-[12.5px] text-fg placeholder:text-fg-3 resize-none"
          ></textarea>
        </div>

        {#if editingEvent?.meetingUrl}
          <div class="flex items-center justify-between rounded-xl border border-line-2 bg-bg/60 px-3 py-2">
            <span class="text-[12px] text-fg-2 flex items-center gap-1.5">
              <Video class="size-3.5" />
              <span>Video conference link ready</span>
            </span>
            <a
              href={editingEvent.meetingUrl}
              target="_blank"
              rel="noopener noreferrer"
              class="inline-flex items-center gap-1 text-[12px] font-semibold text-fg hover:underline"
            >
              <span>Join</span>
              <ExternalLink class="size-3" />
            </a>
          </div>
        {/if}
      </div>

      <div class="flex items-center justify-between pt-2 border-t border-line">
        {#if editingId}
          <button
            type="button"
            onclick={handleDeleteEvent}
            disabled={deleting}
            class="inline-flex items-center gap-1.5 rounded-full border border-rose-500/30 bg-rose-500/10 px-3.5 py-1.5 text-[12px] font-medium text-rose-600 dark:text-rose-400 hover:bg-rose-500/20 cursor-pointer"
          >
            <Trash2 class="size-3.5" />
            <span>{deleting ? 'Deleting...' : 'Delete'}</span>
          </button>
        {:else}
          <span></span>
        {/if}

        <div class="flex items-center gap-2">
          <button
            type="button"
            onclick={() => (modalOpen = false)}
            class="rounded-full border border-line-2 px-4 py-1.5 text-[12.5px] font-medium text-fg-2 hover:text-fg cursor-pointer"
          >
            Cancel
          </button>
          <button
            type="submit"
            disabled={saving}
            class="inline-flex items-center gap-1.5 rounded-full bg-fg text-bg px-4 py-1.5 text-[12.5px] font-semibold hover:opacity-90 cursor-pointer disabled:opacity-50"
          >
            <Check class="size-3.5" />
            <span>{saving ? 'Saving...' : editingId ? 'Save Changes' : 'Create Event'}</span>
          </button>
        </div>
      </div>
    </form>
  </div>
{/if}
