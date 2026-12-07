# UniversalMail — Performance Engineering & Benchmarks

## 1. Engineering Targets

| Metric | Target | Primary Strategy |
|---|---:|---|
| Cold Startup | < 2.0 s | Minimal WebView2 bundle, lazy DB migrations, deferred background sync |
| Cached Account Switching | < 200 ms | Preserved per-account Svelte 5 state + indexed SQLite keyset queries |
| Cached Inbox Opening | < 300 ms | Covering indexes on `(account_id, internal_date DESC)` + 50-row pages |
| UI Responsiveness | 60 FPS | Virtualized/windowed email list, off-thread Rust MIME parsing & FTS5 indexing |
| Idle CPU | ~0% | Event-driven Tokio timers, zero busy-wait loops |
| Memory Footprint | < 200 MB (modest workload) | Native Rust backend (~15–30 MB), WebView2 shared runtime, bounded in-memory message cache |

---

## 2. Scaling to 50–100+ Accounts

1. **Bounded Worker Pool**: A global Tokio `Semaphore` (default: 4 permits, configurable 1–12) caps simultaneous network + DB write operations regardless of whether 5 or 150 accounts are connected.
2. **Priority Scheduling**:
   - Tier 0 (Immediate): User-triggered actions (send, archive, manual sync, active tab switch).
   - Tier 1 (High): Currently focused account tab.
   - Tier 2 (Normal): Background accounts staggered with jitter so 100 accounts never thundering-herd Google's API at the same second.
3. **SQLite WAL & Connection Pool**:
   - `PRAGMA journal_mode = WAL;`
   - `PRAGMA synchronous = NORMAL;`
   - `PRAGMA cache_size = -16000;` (16 MB page cache)
   - `PRAGMA temp_store = MEMORY;`
   - Read queries never block on background sync writes.
4. **Incremental FTS5 Indexing**: Messages are indexed in small transactional batches (25–50 messages) on a dedicated background task so UI queries remain sub-20ms.

---

## 3. Planned Benchmark Suite (Phase 10)

- `bench_account_switch`: Measure IPC + SQLite query latency across 100 simulated accounts with 50,000 total emails.
- `bench_fts5_search`: Measure operator + full-text query latency on 50,000 encrypted FTS5 rows.
- `bench_mime_parse`: Measure recursive MIME parsing + `ammonia` HTML sanitization throughput.
- `bench_memory_idle`: Measure working set after 30 minutes of idle staggered polling across 25+ accounts.
