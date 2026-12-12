# M75-01 source inventory — 2026-12-12

Measured against the live `darkhold` database on thinkcentre and the bundled catalogue at
`crates/scrapers/sources.json`. Counts are `library_items` rows, not works.

## The 15 `sources` rows

| key | enabled | health | items | no work | adapter / catalogue | discovery | next step |
|---|---|---:|---:|---:|---|---|---|
| ao3 | yes | unknown | 2,996 | 914 | `ao3` / `ao3` (added) | tag_page `/tags/{tag}/works` | tag sync queued; 914 no-work rows are backlog |
| chyoa | yes | unknown | 4 | 4 | `chyoa` / `chyoa` (added) | none | add a listing parser |
| efiction | yes | unknown | 0 | 0 | **no single host** — family aggregate | — | split into the concrete eFiction catalogue entries |
| ffnet | yes | unknown | 8 | 8 | `ffnet` / `ffnet` | none | host is behind Cloudflare; metadata-only |
| ficbook | yes | unknown | 0 | 0 | `ficbook` / `ficbook` | none | add a listing parser or leave metadata-only |
| fictionpress | yes | unknown | 0 | 0 | `fictionpress` / `fictionpress` (added) | none | metadata-only until a body probe |
| pawchive | yes | degraded | 26,864 | 209 | `pawchive` / `pawchive` | author_frontier | 26,655 works already materialised; 209 remain |
| questionablequesting | yes | unknown | 1 | 1 | `questionablequesting` / `questionablequesting` (added) | none | XenForo adapter; add a forum-listing parser |
| royalroad | yes | unknown | 0 | 0 | `royalroad` / `royalroad` | none | body pages 403 from this host; blocked by policy |
| scribblehub | yes | unknown | 0 | 0 | `scribblehub` / `scribblehub` | listing | no rows yet; listing is walkable |
| spacebattles | yes | unknown | 0 | 0 | `spacebattles` / `spacebattles` | none | short-key backlog is `sb` below |
| sufficientvelocity | yes | unknown | 0 | 0 | `sufficientvelocity` / `sufficientvelocity` | none | short-key backlog is `sv` below |
| syosetu | yes | unknown | 0 | 0 | `syosetu` / `syosetu` (added) | none | add a listing parser |
| theforce | yes | unknown | 0 | 0 | `theforce` / `theforce` | none | XenForo board; add a forum-listing parser |
| wattpad | yes | unknown | 47 | 47 | `wattpad` / `wattpad` (added) | none | adapter reads story pages; add discovery |

## The short-key backlog (the 83,580)

These rows are stored under short keys, which is why a `sources` join alone reports zero:

| library key | rows | no `work_id` | non-HTTP `source_url` | what it is |
|---|---:|---:|---:|---|
| `sb` | 35,927 | 35,927 | 0 | SpaceBattles threads |
| `sv` | 27,505 | 27,505 | 0 | Sufficient Velocity threads |
| `qq` | 20,148 | 20,148 | 15,714 | 4,434 XenForo threads + 15,714 local EPUB paths |
| **total** | **83,580** | **83,580** | **15,714** | |

`83,580 = 35,927 + 27,505 + 20,148`. The network-fetchable part is **67,866**; the remaining
**15,714** QQ rows point at `/home/alvaro/mnt/thinkcentre/media/literature/fanfiction/archive/qq/epub_flat/*.epub`
and are not reachable by the HTTP body fetcher. They are a local-EPUB ingest card, not a
network import, and must not be counted as a network success.

## Other `library_items` keys with no `sources` row

| key | rows | no work | note |
|---|---:|---:|---|
| `archive` | 28,488 | 0 | raw local archive; 28,488 works already |
| `adultfanfiction` | 44 | 44 | no adapter |
| `fiction_live` | 5 | 5 | no adapter |
| `webnovel` | 2 | 2 | no adapter |

## What the live proof targets

The first live import is `sb` item `fff88a66-b32a-4d5c-9eee-5fd8e18e16c3` →
`https://forums.spacebattles.com/threads/755302/`. A second is `sv`, then a QQ HTTP row
(`https://forum.questionablequesting.com/threads/24411/`). The local QQ EPUB rows are reported
as `skipped_local` until the EPUB card lands.

## Reproduction

```sql
-- 15 named rows
select key, enabled, health, display_name from sources order by key;

-- backlog by library key
select source_key, count(*), count(*) filter (where work_id is null),
       count(*) filter (where source_url !~ '^https?://')
  from library_items group by source_key order by count(*) desc;
```

The catalogue is `crates/scrapers/sources.json`; `Catalogue::get(key)` and
`sources::adapter_key_for(key)` are the two lookups the importer now uses.
