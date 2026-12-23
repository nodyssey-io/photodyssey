# Photodyssey architecture

Status: first draft, 2026-12-23. No code exists yet. This document is the reference for architecture, technology choices and UX; update it in the same change as any decision it describes.

## 1. Requirements and status of this document

These are the **stated requirements**:

- R1. A web application to organise and annotate a photo collection, using the concepts of Obsidian and Logseq (links and references).
- R2. Backend in Rust, frontend in TypeScript with React.
- R3. Admin mode: sees and annotates everything.
- R4. Guest mode: a partial view of a subset of the images, reached through a share link.
- R5. The frontend is internationalised and localised in French and English at all times, in particular dates and calendars (first day of the week, date format).
- R6. Code and comments in English, with explicit names and no abbreviations, except trivial ones.

**Everything else below is a proposal**, open to change until the user accepts it. Section 15 lists the questions whose answers would change the design most.

Working assumptions, also proposals: one administrator, one server process, one collection, photos only (no video), self-hosted.

## 2. Overview

```
Browser (React application, admin or guest)
   |  HTTPS, same origin: JSON and images
Rust server (one process)
   |- HTTP layer: separate admin and guest route trees
   |- domain: references, visibility, dates
   |- import worker: hashing, metadata, thumbnails
   |
   |- SQLite database: annotations, references, metadata, sessions
   `- data directory: original files, generated images
```

Principles:

1. **Originals are never modified.** Annotations live in the database.
2. **The text is the source of truth for references.** The reference table is an index that can be rebuilt from the text.
3. **Guest data goes through one projection** (section 9). Anything not explicitly shared is absent, not hidden by the frontend.

## 3. Domain model

| Concept | Description |
| --- | --- |
| `Photo` | One imported image: content hash, dimensions, capture date, metadata, and a Markdown `body` (its main annotation). |
| `RegionAnnotation` | A rectangle on a photo, in coordinates from 0 to 1 relative to the upright image, with its own Markdown body. For example, a face region containing `[[Alice]]`. |
| `Page` | A titled Markdown note about anything: a person, place, event or theme. Has optional `PageAlias` entries, for example a French and an English name. |
| `Album` | A titled, ordered, manual list of photos with a Markdown body. |
| `Reference` | A link extracted from a body: source, target, position in the text. |
| `ShareLink` | A guest access grant: an explicit list of photos and pages, plus options (section 8). |

There is no separate tag concept: `#beach` is another way to write a reference to the page `beach`, as in Logseq. This gives tags a body, aliases and backlinks for free. The alternative, a distinct tag table, is simpler to query but splits the same idea in two.

### 3.1 Reference syntax

| Text | Meaning |
| --- | --- |
| `[[Alice]]` | Reference to the page titled or aliased "Alice" |
| `[[Alice\|my sister]]` | Same, with a different displayed label |
| `#beach`, `#[[Summer holidays]]` | Tag form of a page reference |
| `[[photo:<identifier>]]` | Reference to a photo |
| `![[photo:<identifier>]]` | Embedded photo |
| `[[2026-07-14]]` | Reference to a day; stored in ISO form, displayed in the reader's locale |

Sources are photo bodies, region bodies, page bodies and album bodies. Targets are a page, a photo or a date. Album targets and references to a single block of text (Logseq style) are left out of the first version.

### 3.2 Reference behaviour

- **On save**, the backend parses the body and replaces that source's references in the same transaction.
- **Unknown title**: the reference is stored as unresolved, with its normalised title, as in Obsidian. No empty page is created. Creating the page, or adding a matching alias, resolves it.
- **Title matching** ignores case and Unicode composition differences, but keeps accents significant. Titles and aliases share one unique namespace.
- **Rename**: every referring body is rewritten in one transaction, so the text stays readable. The alternative, storing identifiers in the text, makes renames trivial but the text unreadable outside the application.
- **Deletion**: references to a deleted page become unresolved again. The interface first shows how many places refer to it.
- **Backlinks** are a query on the reference table by target, returned with the surrounding paragraph. A region's backlinks appear under its photo.
- **Unlinked mentions** (the title appears in the text without a link) are a later phase, built on full-text search.

### 3.3 Dates

A camera normally records local time, often without a time zone, and old scans may only have an approximate date. A photo therefore stores:

- `captured_at_local`: date and time without a zone, never converted to the viewer's zone;
- `capture_offset_minutes`: optional, when the file contains it;
- `capture_date_precision`: `year`, `month`, `day` or `instant`;
- `capture_date_origin`: `metadata` or `manual`. A manual correction keeps the original value.

Technical timestamps (creation, session expiry) are UTC.

## 4. Technology choices

Versions are the latest stable ones on crates.io and npm on 2026-12-23. "Verified" items are listed in section 14.

### 4.1 Backend

| Need | Choice | Reason | Main alternative |
| --- | --- | --- | --- |
| HTTP | `axum` 0.8, `tokio`, `tower-http` | Widely used; middleware from the `tower` ecosystem | `actix-web`: mature, separate middleware ecosystem |
| Database | SQLite in write-ahead logging mode | No server to run; backup is a file; includes full-text search | PostgreSQL: better for several servers or many writers |
| Database access | `sqlx` 0.9 | Asynchronous, SQL checked at compile time, migrations | `rusqlite`: closer to SQLite, but synchronous |
| Full-text search | SQLite FTS5 | Same transaction as the data; can ignore accents | `tantivy`: stronger ranking, second store to synchronise |
| API description | `utoipa` 6 with `utoipa-axum` 0.3 | Generated from Rust types, feeds the TypeScript client | Hand-written OpenAPI: drifts from the code |
| Markdown | `pulldown-cmark` 0.13 | Event parser with an Obsidian-style link option | `comrak`: full syntax tree, GitHub flavour |
| Photo metadata | `nom-exif` 3 | Pure Rust; reads JPEG, PNG, WebP, HEIC and some raw formats | `kamadak-exif`: pure Rust, images only; ExifTool: broadest, external program |
| Decoding, resizing | `image` 0.25, `fast_image_resize` 6 | Pure Rust, no system library | `libvips`: faster on large batches, native dependency |
| Password hash | `argon2` 0.6 | Argon2id | `scrypt` |
| Content hash | `sha2` 0.11 | Standard, checkable with common tools | `blake3`: faster |
| Text encoding of bytes | `data-encoding` 2 | Project rule: **never use the `base64` crate directly** (a transitive dependency is acceptable) | None |
| Dates | `jiff` 1 | Distinguishes civil dates from instants, as section 3.3 needs | `time`, `chrono` |
| Logs | `tracing` | Structured, integrates with `tower-http` | `log` |

Do not add `rusqlite` next to `sqlx`: both link the native SQLite library, and `sqlx-sqlite` 0.9.1 requires `libsqlite3-sys` below 0.41, while 0.41 is already the current release.

### 4.2 Frontend

| Need | Choice | Reason | Main alternative |
| --- | --- | --- | --- |
| Build | Vite 8, TypeScript **6.0** | See the note below | TypeScript 7 |
| Routing | TanStack Router | Typed routes and typed search parameters (filters live in the URL) | React Router 8 |
| Server state | TanStack Query 5 | Cache, invalidation, optimistic updates | SWR |
| Long grids | TanStack Virtual 3 | Only visible thumbnails are rendered | `react-virtuoso` |
| Internationalisation | `react-intl` 13 | ICU plural syntax, `Intl` formatting, lint rule against hard-coded text | `react-i18next`: larger plugin ecosystem, its own plural format |
| Components, calendar | React Aria Components, `@internationalized/date` | Accessible, unstyled, calendar with a configurable first day | Radix with React DayPicker |
| Styling | CSS Modules and custom properties | No extra runtime or class vocabulary | Tailwind CSS |
| Text editor | CodeMirror 6 with autocompletion | Edits the Markdown text itself, so `[[` stays exact | Tiptap: rich text, needs lossless conversion to Markdown |
| API client | `@hey-api/openapi-ts` | Generates typed calls from the OpenAPI document | `openapi-typescript`: its stable release requires TypeScript 5 |

TypeScript 7.1 is current, but `typescript-eslint` 8.77 only accepts versions below 6.1, and the lint rules of section 10 depend on ESLint. Revisit when that range widens. `@hey-api/openapi-ts` is still below 1.0: pin the exact version.

## 5. Repository and backend structure

```
backend/
  migrations/
  source modules:
    domain/        Page, Photo, Reference, CaptureDate; no input or output
    markup/        Markdown parsing, reference extraction, ContentNode tree
    storage/       SQL queries, the only module that sees the database
    visibility/    GuestScope, guest projection and redaction
    library/       original files, generated images, import worker
    authentication/  administrator sessions, share link sessions
    http/          admin/, guest/, errors, OpenAPI
frontend/
docs/ARCHITECTURE.md
```

One Rust crate to start with; module privacy is enough, and splitting later is cheap. Dependencies point inwards: `http` calls services, services call `storage`, and `domain` depends on nothing.

**Bodies are returned as a tree, not as HTML.** `markup` converts Markdown into a list of `ContentNode` (paragraph, emphasis, reference, embedded photo, and so on) with references already resolved. React renders the nodes. This keeps one Markdown interpretation, avoids injecting HTML, and gives redaction a structure to work on. Raw HTML in a body is shown as text. The admin also receives the raw Markdown for editing.

Image processing runs on a bounded blocking pool so that it does not stall requests.

## 6. API

JSON over HTTP under `/api`, described by the generated OpenAPI document.

| Admin route, under `/api/admin` | Purpose |
| --- | --- |
| `/session` | Sign in, sign out |
| `/photos`, `/photos/{photoIdentifier}`, `.../images/{size}`, `.../regions` | Filtered list, detail and editing, image files (`thumbnail`, `preview`, `original`), regions |
| `/pages`, `/albums` | Create, read, update, delete |
| `.../backlinks` on photos and pages, `/dates/{date}` | References to a target |
| `/calendar`, `/search`, `/suggestions` | Photo count per day, full-text search, completion after `[[` |
| `/imports`, `/imports/{importIdentifier}` | Upload, progress |
| `/share-links` | Create, list, change, revoke, preview |

| Guest route, under `/api/guest/{shareLinkIdentifier}` | Purpose |
| --- | --- |
| `POST /session` | Exchange the secret for a session |
| `GET /` | Title, options, number of visible photos |
| `GET /photos`, `/photos/{photoIdentifier}`, `.../images/{size}` | Visible photos |
| `GET /pages/{pageIdentifier}` | Shared pages |
| `GET /calendar`, `GET /search` | Computed from the guest projection only |

Conventions:

- Errors use the RFC 9457 problem format with a stable `code`. The frontend translates the code; the backend sends no user-facing prose.
- Lists use an opaque cursor, not page numbers.
- Editable resources carry a `revision`. A write with an outdated revision returns 409, so two open tabs cannot overwrite each other.
- Identifiers are random version 4 UUIDs. Version 7 would reveal the import time.

## 7. Photo storage and metadata

```
data/
  photodyssey.sqlite
  originals/<first two hash characters>/<hash>.<extension>
  generated/<hash>/thumbnail.jpg, preview.jpg
```

- **Managed library**: import copies files into `originals/`, named by SHA-256 hash. The original file name is kept in the database. The alternative, indexing an existing folder in place, avoids duplication but must handle moved, changed and missing files (question 3).
- **Import steps**: receive to a temporary file, check the real format and pixel limits, hash, detect duplicates, read metadata, generate images, then record the photo. Steps are stored as jobs, so a restart resumes them. An identical file is reported as already present.
- **Generated images**: thumbnail (about 400 pixels) and preview (about 2000 pixels), upright, with **all metadata removed**. JPEG, because the `image` crate only writes lossless WebP. They can be regenerated at any time.
- **Metadata kept in columns**: capture date, camera, lens, exposure, dimensions, coordinates. The full extracted set is also kept as JSON.
- **Formats**: JPEG, PNG and WebP first. HEIC later: metadata is readable in pure Rust, but decoding pixels needs `libheif-rs` and the native `libheif` library (LGPL). Raw formats are out of scope for now.
- **Backup**: a consistent database copy plus `originals/`. `generated/` need not be saved.
- **Export**: Markdown files with front matter plus originals, so that annotations are never locked in.

## 8. Authentication and share links

**Administrator.** One account, created by a command on the server, so there is no open registration page. Password hashed with Argon2id; sign-in attempts are rate limited. The session is a random 256-bit token in a `Secure`, `HttpOnly`, `SameSite=Strict` cookie; only its SHA-256 hash is stored. Writes also check the `Origin` header.

**Share link.** The address is `/share/{shareLinkIdentifier}#{secret}`.

1. The secret is 256 random bits, encoded with `data_encoding::BASE64URL_NOPAD`.
2. It sits in the URL fragment, which browsers do not send to the server, so it stays out of access logs and `Referer` headers.
3. The frontend posts it to `/session`, then removes it from the address bar. The server compares hashes and sets an `HttpOnly` cookie whose `Path` is that share link only. Several links can be open in one browser.
4. Every guest request re-checks revocation and expiry, so revoking takes effect immediately.

Only the hash is stored, so the full address is displayed once. A lost address is replaced by generating a new secret, which cancels the old one.

**Content is a fixed list.** A share link holds explicit photos and pages. It can be filled from an album, a search or a selection, but adding a tag or an album entry later never publishes a photo silently. A live link to an album could be an explicit option later.

**Options**, all off by default:

| Option | Effect when on |
| --- | --- |
| `include_annotations` | Photo and region bodies are shown, redacted as in section 9 |
| `include_capture_date` | Date, date ordering and calendar |
| `include_camera_metadata` | Camera and exposure |
| `include_location` | Coordinates |
| `allow_original_download` | Original file, **with all its embedded metadata**; the interface warns about location and date |

An optional password and an expiry date can be set per link. Guests are read-only.

## 9. Guest isolation

The rule: **a guest response must be the same as if the non-shared data did not exist**, except for the neutral placeholder described below.

| Possible leak | Protection |
| --- | --- |
| Direct access to a photo, page or image file | Membership check on every request; unknown and forbidden both return the same 404 |
| Link to a non-shared target | The node becomes `UnavailableReference`, with no title, label, identifier or kind. Custom labels are removed too, since `[[Alice\|my sister]]` still describes Alice |
| Embedded non-shared photo | Same placeholder |
| Tag or unresolved title | Same placeholder; a tag is a page reference |
| Backlinks | Only from shared, visible sources; the snippet is redacted too |
| Search | Runs on redacted text, never on the admin index. Otherwise searching "Alice" would reveal who is behind a placeholder |
| Suggestions, unlinked mentions | No guest route |
| Counts, calendar, facets | Computed after filtering |
| Ordering | By capture date only if shared, otherwise by the order set in the link |
| Metadata | Fields absent unless the option is on; original file name and import date never sent |
| Image files | Generated images carry no metadata |
| Browser and proxy caches | `Cache-Control: private`; a strict `Referrer-Policy`; pages marked `noindex` |

**Enforcement in the code:**

- Admin and guest have separate route trees, handlers and **response types**. `GuestPhoto` is not `AdminPhoto` with empty fields, so a new admin field cannot leak by default.
- A `GuestScope` can only be built by the guest authentication layer. Guest storage functions require it, and their SQL always joins on the photos or pages of the link. Guest handlers have no access to admin functions.
- An administrator cookie is ignored on guest routes, so "preview as guest" shows exactly what a guest gets.
- Guest search scans the redacted projection of the link in memory. The cost is proportional to the size of the share. If this becomes too slow, add an index per link built from the same projection.

**Known limit**: names typed as plain text, or visible in the picture itself, cannot be detected. The share screen therefore shows a guest preview before creation, and lists the pages referenced but not shared.

## 10. Internationalisation

- **Two settings**: `language` (`fr` or `en`) and `regionalFormat` (for example `fr-FR`, `en-GB`, `en-US`). They are separate because English alone does not settle dates: weeks start on Sunday in `en-US` and on Monday in `en-GB`. The default comes from the browser's languages. A third setting can override the first day of the week.
- **Storage**: with the account for the admin, in the browser for a guest. Both modes have the language selector. The `lang` attribute follows the language.
- **Messages**: `frontend/source/messages/fr.json` and `en.json`, with explicit keys such as `shareLink.revoke.confirmation`, and ICU plurals. Both languages are delivered in the same change.
- **Dates**: one module, `localization/`, wraps `Intl.DateTimeFormat` and `@internationalized/date`. Components never format a date themselves. It handles partial precision ("July 1987" / "juillet 1987"), relative dates and ranges.
- **First day of the week**: `@internationalized/date` uses the browser's `Intl.Locale` week data when present and its own table otherwise. This matters because Firefox only gained `getWeekInfo` in version 153.
- **Date entry**: segmented fields in the regional order, never a free text format. The API and stored text always use ISO dates.
- **Sorting** of titles uses `Intl.Collator` for short lists. For paginated lists the server uses a sort key without accents or case.
- **User content is not translated.** Page aliases let one page answer to a French and an English name.
- **Checks in continuous integration**: identical key sets in both files, no unused key, and the `no-literal-string-in-jsx` rule of `eslint-plugin-formatjs`.

## 11. Frontend structure and UX

```
frontend/source/
  application/    entry point, routes, providers
  features/       photos, pages, albums, calendar, search, imports, shareLinks
  guest/          guest screens; may not import admin features (lint rule)
  components/     shared, without business logic
  localization/   messages, settings, date formatting
  generated/      API client, never edited by hand
```

Admin and guest are separate bundles loaded on demand; security does not depend on it.

**Admin screens**

- **Library**: virtualised grid grouped by month, filters kept in the URL, multiple selection to add a reference, add to an album or share. A filter shows photos without annotation, to work through a backlog.
- **Photo**: large image with regions; side panel with body, references, backlinks and metadata. Arrow keys move to the next photo without leaving the editor context.
- **Page**: body, gallery of the photos that refer to it, then other backlinks with context.
- **Calendar**: month and year views with photo counts; a day shows its photos and the notes that mention it.
- **Quick switcher**: one keyboard shortcut to open or create any page, album or date.
- **Import**: drop files, see progress, duplicates and errors.
- **Share links**: list with status and expiry; creation in three steps: content, options, guest preview.

**Annotating** is the central action: typing `[[` or `#` opens completion on titles, aliases and dates, with "create page" last. Text saves automatically, with a visible state. Drawing a rectangle opens a small editor in place.

**Guest screens**: gallery, photo view, shared pages, and calendar and search where the options allow. An unavailable reference is shown as a discreet neutral word ("private" / "privé"), not as a broken link. Expired and revoked links show the same message.

The interface targets keyboard use, screen readers, phones and a dark theme. A graph view is a possible later addition, not a goal of the first versions.

## 12. Testing

| Level | Tool | Focus |
| --- | --- | --- |
| Domain and markup | Rust tests, `proptest` | Extraction, rename, title matching, partial dates |
| Storage and API | Rust tests with a temporary database | Migrations, conflicts, errors |
| **Guest isolation** | Dedicated suite, below | Section 9 |
| Frontend units | Vitest, Testing Library | Every date test runs in `fr-FR`, `en-GB` and `en-US` |
| End to end | Playwright | Import, annotate, share, open as guest, revoke; in both languages |

The guest isolation suite has two parts, and both block a merge:

1. **Marker test**: all non-shared titles, labels, bodies, file names and metadata contain a unique marker. The test calls every guest route listed in the OpenAPI document and fails if the marker appears. A new guest route without a test case also fails.
2. **Comparison test**: two libraries with the same shared data but different non-shared data must give identical guest responses, including counts, order and search results.

## 13. Delivery plan

Each phase is usable and includes both languages and its tests.

| Phase | Content | Done when |
| --- | --- | --- |
| 0. Foundation | Both projects, continuous integration, generated client, language and regional settings, sign-in | An empty application runs in French and English |
| 1. Library | Import of JPEG, PNG and WebP, generated images, grid, photo view, capture date | A real folder can be imported and browsed |
| 2. References | Bodies, pages, completion, backlinks, rename, unresolved references | Photos can be organised with links alone |
| 3. Sharing | Share links, guest projection and screens, isolation suite | A link can safely be sent to someone |
| 4. Finding | Full-text search, calendar, albums, quick switcher | |
| 5. Depth | Regions, Markdown export, HEIC, unlinked mentions | |
| Later | Map, graph, live album sharing, block references, video | On request |

Guest isolation shapes the types from phase 0: the two route trees and `GuestScope` exist before the first guest screen. Phases 4 and 5 add their guest counterpart to the isolation suite. Before phase 4, a share link is filled from a selection.

## 14. What was verified

**Verified** on 2026-12-23 against crates.io, npm, published packages or official documentation: the versions in section 4; the version ranges of `utoipa-axum`, `sqlx-sqlite`, `typescript-eslint` and `openapi-typescript`; FTS5 in the bundled SQLite build and its accent removal; the WebP limitation of `image`; the link option of `pulldown-cmark`; the formats `nom-exif` claims; the `libheif` dependency and licence; the hard-coded text lint rule; the first-day property of the React Aria calendar; the week data fallback of `@internationalized/date`; the first day of the week in the three regional formats (Node.js 22); browser support for `getWeekInfo` (MDN data).

**Not verified**, to confirm with a small prototype in the phase concerned: that these libraries work together (nothing has been compiled); that `pulldown-cmark` handles labels, tags and embeds as in section 3.1 (tags will probably need our own pass); that `@hey-api/openapi-ts` accepts the document `utoipa` produces; colour profiles when resizing; import speed. Comparisons with alternatives come from general knowledge, not measurements.

## 15. Open questions

1. **Collection size**: thousands, or hundreds of thousands of photos? This affects the import design, generated images and possibly SQLite.
2. **Hosting**: a home server, a rented server or a personal computer? Is it reachable from the internet? This affects HTTPS, uploads and backup.
3. **Originals**: may Photodyssey copy them into its own library, or must it index an existing folder without touching it? This is the most structural question for section 7.
4. **Users**: a single administrator for good, or several people who annotate, with authorship?
5. **Source of truth**: is a database with Markdown export acceptable, or must notes be plain files that Obsidian can open and edit directly?
6. **Guests**: strictly read-only, or able to comment? Should a share follow an album automatically?
7. **Redaction**: is replacing a private reference by a neutral word right, or should annotations containing one be hidden entirely?
8. **Granularity**: are references to whole photos, regions and pages enough, or are Logseq-style block references needed? Adding blocks later would change the storage of bodies.
9. **Formats**: are HEIC, raw files or videos present in the collection?
10. **Classification**: are links, tags and albums enough, or are ratings and favourites also expected?
