# Photodyssey architecture

Status: tenth draft, 2026-12-23. Phases 0, 1a, 2 and 3a (section 13) are implemented. This document is the reference for architecture, technology choices and UX; update it in the same change as any decision it describes.

## 1. Decisions and status of this document

**Decided by the user:**

- D1. A web application to organise and annotate a photo collection with links and references, in the spirit of Obsidian and Logseq. Rust backend, TypeScript and React frontend.
- D2. Admin mode sees and annotates everything; there can be several admins. Guest mode is a partial view through a share link.
- D3. French and English at all times, with localised dates and calendars.
- D4. Code and comments in English, explicit names, no abbreviations except trivial ones.
- D5. Everything is built on the `ref`: a `ref_type` and a `ref_name`. Links and tags are two ways to write one. Users can create ref types. A ref can carry its own text.
- D6. Originals stay in their own directories and are never copied. The application indexes them and generates copies suited to viewing.
- D7. A missing original can be searched for in another directory tree, by file name or hash.
- D8. Scale: from tens of thousands to hundreds of thousands of photos.
- D9. Hosted on a home server, reachable from the internet, typically through a Cloudflare tunnel with Zero Trust.
- D10. Pluggable authentication: password, passkey, Cloudflare identity; later Google or Apple.
- D11. No raw formats, no retouching. EXIF data feeds refs such as `Camera` and `Lens`.
- D12. The interface follows the Lightroom library (section 11). On mobile it must be fluid, with navigation like Google Photos.
- D13. A share is live: a photo added later to a shared album is published. Only an explicit attachment publishes a photo, never a mention in a text.
- D14. In a share, following a ref (a person, a city) shows its photos **within the share**, never the whole library.
- D15. HEIC, video, HDR JPEG and HDR JPEG XL must be supported.
- D16. Guests do not see the names of other albums that contain a shared photo.
- D17. A share is a public URL, whatever serves it. The Cloudflare terms (section 8.1) are an accepted risk.
- D18. Reference machine: Core i7, 32 GB of memory, ZFS raidz1 disks. Small NAS devices are not a target.
- D19. Lightroom keywords become `Keyword` refs, which can then be merged into others.
- D20. Refs form a tree: at most one parent each, of any type, and a parent includes the photos of its descendants. A photo can carry any number of refs.
- D21. Following a ref stays in the current context by default; the whole library is one gesture away.
- D22. In the left panel, every ref is found under the section of its own type, even when it is nested in a ref of another type.
- D23. Admins can also browse by directory, from the left panel. Guests cannot: paths are never sent to them.
- D23. No Obsidian integration and no export. An MCP server may come later.
- D24. A photo has one rating, from 0 to 5 stars, shared by all admins. The one written by Lightroom is only a starting point: it can be changed, and a change wins over the file from then on. Guests never see it.

**Everything else is a proposal**, open to change until the user accepts it. Section 15 lists the open questions.

## 2. Overview

```
Browser (React application, admin or guest)
   |  HTTPS, through the Cloudflare tunnel
Rust server (one process)
   |- HTTP layer: separate admin and guest route trees
   |- services: refs, photos, sharing (also the entry point for a future MCP server)
   |- background jobs: scanning, hashing, metadata, generated images
   |
   |- source directories: original photos, READ ONLY
   |- SQLite database: annotations, refs, metadata, accounts
   `- data directory: generated images
```

Principles:

1. **Originals are never written, moved or deleted.** The source directories should be mounted read-only, so that the operating system enforces it.
2. **The database is the only home of annotations.** With no export, its backup is essential (section 7.6).
3. **Guest data goes through one projection** (section 9). Anything not shared is absent, not hidden by the frontend.

## 3. Domain model

| Concept | Description |
| --- | --- |
| `RefType` | A category: `Country`, `Person`, `Album`... Built in or created by a user. |
| `RefNode` | One ref: a `ref_type`, a `ref_name`, an optional parent, an optional text (`description`) and an optional cover photo. |
| `RefAlias` | Another name for the same ref, such as `Japan` and `Japon`. |
| `MediaItem` | One photo or video (`media_kind`): hash, dimensions, duration, capture date, metadata, `caption`. |
| `MediaFile` | One place where that item is found: source directory, relative path, size, modification date, status. |
| `MediaRef` | The fact that a photo carries a ref, with its origin (section 3.4). |
| `SourceDirectory` | A root directory to index. |
| `Account`, `AccountIdentity` | An admin, and each way that person can sign in. |
| `ShareLink` | A guest access grant. |

**Vocabulary.** In this document, "photo" also means video unless stated otherwise; code says `MediaItem`. `ref` is the product's own term and an accepted exception to the no-abbreviation rule. It is however a reserved word in Rust and a special property in React, so code uses `RefNode`, `ref_node` and `refNode`, never a bare `ref`.

### 3.1 Syntax

| Text | Meaning |
| --- | --- |
| `[[City/Paris]]` | **Link**: shown inline in the text |
| `[[Person/Alice\|my sister]]` | Link with another displayed label (proposal) |
| `#City/Paris` | **Tag**: not shown in the text, but listed beside it |
| `#[[Album/Japan 2026]]` | Tag whose type or name contains a space |
| `[[Country/France/City/Paris]]` | Hierarchical path, read as type/name pairs |

Where tags appear (tooltip, margin or corner) is left to the UX work.

**Reserved characters.** Real names contain slashes: the lens `EF 24-70mm f/2.8L` would break the pairs. A slash in a name is written `\/`, and `|`, `]` and `\` are escaped in the same way. Completion inserts this automatically. An odd number of parts is reported as an error in the editor rather than guessed.

Text is otherwise light Markdown: emphasis, lists and web links.

### 3.2 Hierarchy

**Every ref has at most one parent, of any type.** One mechanism covers both examples:

```
Country/France                      Album/Voyage Japon 2026
  City/Paris                          Album/Tokyo - jour 1 - Shinjuku
Country/USA                           Album/Kyoto
  City/Paris
```

- A ref is identified by **its full path**, so the two cities named Paris are different refs. A name is unique for a given type and parent, ignoring case.
- **A parent includes its descendants.** A photo in `Tokyo - jour 1` appears in `Voyage Japon 2026`, and one in Paris appears in France. The grid offers "this level only".
- A photo is attached only to the most precise ref; the rest follows from the tree.
- **Short forms are accepted when typing**: `[[City/Paris]]` works if only one exists, otherwise completion asks which. A path is first read from the root, then as the end of a longer path; if neither exists, the ref is created. On save, the text always stores the full path, so creating a second Paris later cannot change the meaning of old text. The interface displays only the last name.
- Renaming, moving or merging a ref, or changing its type, rewrites the texts that mention it, in one transaction. Cycles are refused.
- Deleting a ref leaves its name as plain text where it was linked, and hands its children to its parent. Photos are never affected.
- A ref type may suggest a usual parent type (City in Region or Country), but nothing is enforced.

Alternatives considered: *flat refs with slashes in the name* (simple, but Paris in France and in the USA have no real link to their country, and moving a sub-album is a mass rename); *several parents per ref* (more expressive, but paths are no longer unique and sharing becomes hard to predict).

### 3.3 Ref types

| Origin | Types |
| --- | --- |
| Requested | `Country`, `City`, `Place`, `Person`, `Camera`, `Lens`, `Album` |
| Proposed | `Region` (between country and city), `Event` (wedding, festival), `Animal`, `Activity` (hiking, diving), `Photographer` (useful with several admins), `Keyword` (anything without a better type) |

Built-in types have an English key in stored text and a **translated display name**: `Country` is shown as "Pays" in French, and typing `[[Pays/` also completes to it. User-created types have one name and optional translations. Each type has an icon and a colour.

Tags without a type, such as `#sunset`, are not in the requested syntax. They could be a shorthand for `#Keyword/sunset` (question 1). Until that is settled they are ordinary text; typing `#sun` still offers the matching refs of every type.

### 3.4 How a photo carries a ref

| `MediaRef` origin | Source |
| --- | --- |
| `manual` | Attached by an admin, usually on a selection |
| `caption` | A link or tag in the caption |
| `metadata` | Deduced from EXIF data |

A photo appears under a ref whatever the origin. Several origins can coexist: removing a word from a caption does not remove a manual attachment. Refs attached manually are **not** written into the caption, so captions stay clean and mass editing never rewrites them.

**Only `manual` attachments count for sharing** (section 8.2). This is decision D13. Otherwise, writing "same light as in `[[Album/Japan 2026]]`" under a private photo would publish it.

References written in a ref's own text (for example `Album/Japan 2026` mentioning `Person/Alice`) create backlinks between refs, but do not affect photos.

**Unknown refs**: writing `[[Person/Bob]]` creates the ref on save, since both type and name are known. An unknown *type* is never created from text, so that a typing mistake does not add a category; the editor offers to create it. A reference that cannot be understood (unknown type, several possible refs, missing part) is saved as typed, shown as plain text and pointed out in the editor: nothing is guessed and nothing is lost. Refs without photo, text or child can be listed and cleaned up. **Merging** two refs moves everything to one and keeps the other name as an alias. Merging and deleting cannot be undone, so the interface asks first.

### 3.5 Captions and mass editing

Annotating means attaching refs and writing a caption, on one photo or many. A longer description is left out for now (section 15); it would be one more text column with the same syntax.

- Applying a caption to a selection offers **replace, append, or only where empty**, and says how many existing captions are affected.
- Each photo has its own copy: correcting one does not change the others.
- Every mass operation is recorded with its author and previous values, and **can be undone**. With a selection of 2,000 photos, a mistake is otherwise irreparable. Undoing leaves alone the photos changed since, and says how many. Operations are kept 30 days.
- Detaching removes `manual` and `metadata` attachments. A ref written in the caption stays until the caption changes.
- The author of an attachment and of an operation is recorded.

### 3.6 Dates

Cameras record local time, often without a zone. A photo stores `captured_at_local` (never converted), an optional `capture_offset_minutes`, a `capture_date_precision` (`year`, `month`, `day`, `instant`, for scans) and a `capture_date_origin` (`metadata`, `manual`). A manual correction never touches the file. It is a mass operation like the others, on one photo or a selection: the date is shifted by hours and minutes (photos without a date are left alone), or replaced by one date and time for all. It drops the recorded offset, which belonged to the wrong date, can be undone, and survives a new reading of the file, whose own metadata stays in the stored JSON. A photo dated by hand counts as annotated. Photos without a date have their own "Undated" entry in the date tree. The file modification date is not used silently as a capture date.

### 3.7 Ratings

A photo stores a `rating` from 0 (no stars) to 5 and a `rating_origin` (`metadata`, `manual`, or none). It starts from what the file says, `xmp:Rating` as Lightroom writes it or else the EXIF tag used by Windows; a file marked as rejected (`-1`) has no stars. Lightroom only writes it to an original when asked to save the metadata to the file, and never writes its flags.

- **As long as nobody changed it, the rating follows the file**, whenever that is read again.
- **Set by hand, it stays**, whatever the file says later. Zero stars is such a choice too. The file itself is never written.
- Rating is a mass operation like the others, on one photo or a selection, and can be undone. A photo rated by hand counts as annotated.
- When two photos become one (section 7.2), a rating set by hand wins over one from a file; of two set by hand, the higher is kept.

## 4. Technology choices

Versions are the latest stable ones on 2026-12-23. Section 14 states what was verified.

### 4.1 Backend

| Need | Choice | Reason | Main alternative |
| --- | --- | --- | --- |
| HTTP | `axum` 0.8, `tokio`, `tower-http` | Widely used, `tower` middleware | `actix-web` |
| Database | SQLite, write-ahead logging | Nothing to administer at home; a few million rows and a handful of admins are well within reach | PostgreSQL: for several servers or heavy concurrent writing |
| Database access | `sqlx` 0.9 | Asynchronous, SQL checked at compile time, migrations | `rusqlite`: synchronous |
| Full-text search | SQLite FTS5 | Same transaction as the data, can ignore accents | `tantivy`: second store to synchronise |
| API description | `utoipa` 6, `utoipa-axum` 0.3 | Generated from Rust types, feeds the TypeScript client | Hand-written OpenAPI |
| Text parsing | Our own small parser | The Markdown kept is very light, and rewriting refs needs exact positions with every other byte untouched | `pulldown-cmark` plus a ref parser |
| Photo and video metadata | ExifTool, as an external program kept running | On the sample files it reads everything needed: lens, Lightroom keywords, time offset, Sony and Android video data | `nom-exif`: pure Rust, but limited to EXIF |
| Decoding, resizing | `libvips` 8.19 or later, through its command or a binding (`libvips` 2.3, `rs-vips` 0.8) | One library for JPEG, JPEG XL, HEIC, WebP, AVIF and HDR JPEG; fast and frugal with memory | `image` with `fast_image_resize`: pure Rust, but neither HEIC nor HDR gain maps |
| Video | `ffmpeg` and `ffprobe`, as external programs | Reference tool: metadata, poster image, conversion | `ffmpeg-next`: linked library, a crash would reach the server |
| File hash | `blake3` 1 | Cryptographic and fast on a modest processor without dedicated instructions | `sha2`: standard, slower there |
| Directory reading | `walkdir` 3, optionally `notify` 9 | Periodic scan is the reference; notifications only speed it up | |
| Passwords | `argon2` 0.6 | Argon2id | `scrypt` |
| Passkeys | `webauthn-rs` 0.6 | Server side of WebAuthn | |
| Cloudflare identity | `jsonwebtoken` 12 | Verifies the signed Access token | |
| Google, Apple (later) | `openidconnect` 4 | Standard protocol | |
| Session and link token hash | `blake3` 1 | Tokens are random, so a fast hash is enough; already used for files | `sha2` |
| Bytes as text | `data-encoding` 2 | Project rule: **never use `base64` directly** (transitive is fine) | |
| Dates | `jiff` 1 | Distinguishes civil dates from instants | `chrono` |
| Settings | Environment variables, `dotenvy` 0.15 for an optional `.env` file | Suits containers and development alike; the environment wins | A configuration file |
| Logs | `tracing` | Structured | |

D15 makes native libraries unavoidable, so the server is delivered as a **container image** that includes them (`Dockerfile`, published on `ghcr.io` for amd64 and arm64 by GitHub Actions, with a deployment example in `deploy/`). It is based on Debian, with the media tools taken from conda-forge as in continuous integration, because Debian's `libvips` is too old for HDR. It runs as an unprivileged user, serves the built frontend itself, and reads the originals from a read-only mount. Decoding runs in **separate worker processes** with memory and time limits: a damaged file can stop a worker, never the server.

SQLite must be on a local disk, never on a network share. Do not add `rusqlite` next to `sqlx`: both link the native library, with conflicting version ranges.

Code that holds a connection or a transaction must never ask the pool for another one: when as many requests as the pool has connections do so together, they wait for each other until the timeout. The catalog of refs is therefore kept in memory by read transactions only (`read_with_catalog`), which see nothing but committed data; a write transaction uses it without replacing it.

### 4.2 Frontend

| Need | Choice | Reason | Main alternative |
| --- | --- | --- | --- |
| Build | Vite 8, TypeScript **6.0**, ESLint **9** | `typescript-eslint` 8.77 does not accept TypeScript 7 yet, nor `eslint-plugin-jsx-a11y` ESLint 10 | TypeScript 7 |
| Routing | TanStack Router | Filters typed and kept in the URL | React Router 8 |
| Server state | TanStack Query 5 | Cache, optimistic updates | SWR |
| Grid, film strip | Own virtualisation | Heights come from month counts, and browsers limit the height of an element, so scrolling is scaled for very large libraries | TanStack Virtual 3 |
| Viewer | PhotoSwipe 5 | Swipe, pinch and zoom ready for phones; works inside the page as well as full screen | `@use-gesture/react` |
| Placeholders | `thumbhash` 0.1 | About 25 bytes per photo | BlurHash |
| Internationalisation | `react-intl` 13 | ICU plurals, lint rule against hard-coded text | `react-i18next` |
| Components | React Aria Components, `@internationalized/date` | Accessible tree, menus, calendar with configurable first day | Radix |
| Styling | CSS Modules, custom properties | No extra runtime | Tailwind CSS |
| Text editor | CodeMirror 6 | Exact text, completion after `[[` and `#` | Tiptap: needs lossless conversion |
| API client | `@hey-api/openapi-ts`, exact version pinned | Typed calls from OpenAPI | `openapi-typescript` |

## 5. Repository and backend structure

```
backend/
  migrations/
  source modules:
    domain/          RefNode, RefPath, MediaItem, CaptureDate; no input or output
    markup/          text parsing, ref extraction, ContentNode tree
    storage/         SQL queries, the only module that sees the database
    services/        operations shared by HTTP and a future MCP server
    indexing/        scanning, hashing, metadata, relocation
    imaging/         generated images and videos, their cache
    visibility/      GuestScope, guest projection and redaction
    authentication/  identity providers, sessions, share link sessions
    http/            admin/, guest/, errors, OpenAPI
frontend/
docs/ARCHITECTURE.md
```

Directories are created when a phase needs them. One Rust crate to start with. Dependencies point inwards; `domain` depends on nothing.

Texts are returned as a tree of `ContentNode` (paragraph, emphasis, link, tag...), not as HTML. One parser decides, nothing is injected into the page, and redaction works on a structure. An admin also receives the raw text for editing.

## 6. API

JSON under `/api`, described by the generated OpenAPI document.

| Admin route, under `/api/admin` | Purpose |
| --- | --- |
| `/session`, `/account/identities`, `/accounts` | Sign in and out, own sign-in methods, admins |
| `/timeline`, `/timeline/{month}` | Photo count per month for a filter, then the photos of one month |
| `/media/{mediaIdentifier}`, `.../images/{size}`, `.../original`, `.../video`, `.../video/status` | Detail and editing, files (partial requests supported, needed to seek in a video) |
| `/media-operations`, `.../{operationIdentifier}/undo` | Mass operations on a selection |
| `/dates` | Year, month and day tree with counts |
| `/ref-types`, `/refs`, `/refs/{refIdentifier}`, `.../children`, `.../backlinks`, `.../counts`, `.../merge` | Ref tree, text, organisation |
| `/ref-suggestions`, `/text-previews`, `/selection-summaries` | Completion, checking a text while it is typed, what a selection has in common |
| `/search` | Full-text search |
| `/source-directories`, `.../scan`, `/missing-files`, `/relocations` | Indexing and lost files |
| `/share-links`, `.../address`, `.../preview`, `/share-previews`, `/media-sharing` | Create, list, change, revoke, new address, open as a guest; what a share would show; never share |

| Guest route, under `/api/guest/{shareLinkIdentifier}` | Purpose |
| --- | --- |
| `POST /session` | Exchange the secret for a session |
| `/`, `/timeline`, `/media/...`, `/dates`, `/ref-types`, `/refs`, `/view-refs`, later `/search` | Same shapes, own types, computed from the guest projection only |

- **The timeline keeps the grid fast at D8 scale.** Month counts give the full scroll height and the scrubber at once; months load as they approach the screen, with identifier, aspect ratio and a tiny placeholder per photo.
- **A selection** is either a list of identifiers or "everything matching this filter, except these", so "select all" on 50,000 photos stays a small request.
- Errors follow RFC 9457 with a stable `code` that the frontend translates.
- Editable resources carry a `revision`; an outdated write returns 409. This matters with several admins.
- Public identifiers are random version 4 UUIDs, which reveal neither order nor date.

## 7. Photo indexing and storage

### 7.1 Scanning

Source directories are chosen in the interface, inside the roots allowed by the server configuration, and may not overlap.

1. List the files of each source directory; ignore unsupported formats, hidden files and symbolic links.
2. Same path, size and modification date as before: nothing to do.
3. Otherwise compute the hash, then read the metadata and generate the images as background jobs.

Jobs are stored, so a restart resumes them. Recent photos go first, and the photos already processed can be used meanwhile. Source directories are scanned at start, every hour (configurable) and on request. A file modified in the last seconds is left for a pass that follows shortly, since it may still be being copied. File notifications can be added later for local disks; the scheduled scan remains the reference, because notifications can be lost, for example while the server is stopped.

**Order of magnitude** (estimate): 300,000 photos of 8 MB are 2.4 TB. Reading them once at 150 MB/s takes about 4 to 5 hours; decoding and resizing at about half a second per photo (0.35 s for both sizes on a recent Mac, for 12 megapixels) adds some 40 hours of one core. On the reference machine (D18), with 6 cores at work, that is roughly **one night**, video conversion excluded. The import runs in the background with visible progress, a limit on the number of cores and a pause button.

### 7.2 Identity of a photo

Annotations belong to the `MediaItem`, never to a path.

| Situation | Result |
| --- | --- |
| Same hash at two paths | One photo with two `MediaFile` entries: duplicates are visible and annotated once |
| Path gone, same hash found elsewhere in a scan | Relocated automatically |
| Same path, new hash | Same photo, changed file (edited by another program): images and metadata are refreshed, annotations kept |
| Same path, new hash that another photo already has | The two become one: attachments are united and the captions kept, one after the other |
| Path gone, nothing found | `missing`; the photo stays visible thanks to its generated images |
| Whole source directory missing or empty | Scan suspended and reported: probably an unmounted disk. **Nothing is marked missing** |

Paths are stored relative to the source directory, so moving a whole library means changing one setting. File names are compared after Unicode normalisation, since macOS and Linux may write accents differently.

### 7.3 Finding missing originals

The admin picks another directory tree on the server, inside roots allowed in the configuration. The search first compares names and sizes, then hashes only the candidates:

- **same hash**: certain match, can be accepted in bulk;
- **same name, different hash**: shown side by side with the known image, confirmed one by one;
- several candidates: the admin chooses.

If the photos are not in an indexed source directory, the application offers to add it. A photo that is lost for good can be removed from the index; annotations are deleted only then, or when a source directory is removed from the index. Both are explicit, and removing a directory first says how many annotated photos it concerns.

### 7.4 Generated images

Files are `generated/<first two hash characters>/<hash>/<size>`, upright, with **all metadata removed**.

| Size, longest side | Use | When | Estimate for 300,000 photos |
| --- | --- | --- | --- |
| Placeholder (some 25 bytes) | Shown before loading | At import, in the database | Negligible |
| 400 pixels | Grid, film strip | At import | 12 GB |
| 1920 pixels | Phone, full HD | At import | 120 GB |
| 3840 pixels | 4K screen, zoom | **On demand**, in a cache with a size limit | Limited (all of them would need about 540 GB) |

Generating every 4K image would cost a good part of the disk space that D6 aims to save, hence the cache. When the original is missing, 1920 pixels is the maximum. An intermediate 1080-pixel size may be added if phones need it.

JPEG first. `libvips` also writes lossy WebP and AVIF, which would save bandwidth on the home connection; AVIF is slow to encode at this scale. Measure in phase 1 before deciding. The frontend picks a size from the screen and pixel density.


**Rendering version.** Each item records the version of the rendering rules that produced its images. When the rules change, or when files are lost, images are generated again at low priority while the current ones stay served. The image address contains the content hash and this version, so browsers can keep images for a year.

**No trace of the original** remains in generated images: colours are converted to a built-in sRGB or P3 profile, because even the profile of a phone names its maker.

### 7.5 HEIC, HDR and video

**Input formats**: JPEG (including HDR), JPEG XL (including HDR), HEIC, PNG, WebP, and MP4 or MOV video. A prototype on eight real files (section 14) settled most of what follows.

- **HEIC and JPEG XL**: most browsers cannot display them, so everyone sees the generated images. The original stays downloadable.
- **HDR output is always a JPEG with a *gain map*** (Ultra HDR, ISO 21496-1): a normal image plus a brightness map that HDR screens apply. A screen or browser without HDR shows the normal image, so one file serves everyone. The 1920 and 3840 sizes keep the map, 400-pixel thumbnails do not.
- **HDR input** is recognised by its content, not its extension: a gain map in a JPEG, or a PQ or HLG transfer function in a JPEG XL. PQ images must be converted explicitly (`CICP2scRGB` with the primaries and transfer function of the file) before resizing. The default conversion of `libvips` treats them as ordinary images and **silently loses the highlights**.
- **Video always gets a 1080p H.264 version with AAC sound**, at about 6 Mbit/s and 60 frames a second at most. Even files that browsers can play are too heavy to stream from home: 26 Mbit/s for the phone samples, 107 Mbit/s for the camera, whose sound is not playable in browsers either. It is **produced when someone presses play**, not ahead of time: converting a whole library would take days and disk space for videos nobody watches. `.../video/status` starts the conversion and tells how far it is, the viewer asks it every second, and `.../video` then serves the file in parts. Two conversions run at once; one still waiting that nobody has asked about for 30 seconds is dropped, and a failure is remembered for 5 minutes. The files form a cache with a size limit (`PHOTODYSSEY_VIDEO_CACHE_MEGABYTES`, 50 GB by default). The time limit of the tools applies to a silent `ffmpeg`, not to a long conversion. The encoder of the Mac is used if a trial at the first conversion succeeds, `libx264` otherwise; Linux hardware encoders are left for when the container image exists. The poster image is generated at import.
- **HDR video** (PQ or HLG) becomes ordinary BT.709 through a colour table that the server computes, since `ffmpeg` builds do not all have a filter for it. Standard white stays bright and highlights are compressed.
- **Motion photos** (Android) are JPEG files with a short MP4 appended, described in their XMP data: one item, whose clip is extracted like a video. **Live Photos** (iPhone) store the clip in a separate MOV file, recognised by its content identifier: also one item.
- **Everything sent to a guest is stripped of metadata**, including the clip inside a motion photo. An original offered for download is the only exception (section 8.2).

### 7.6 Metadata and backup

Capture date, camera, lens, exposure, dimensions and coordinates have their own columns; the full set is kept as JSON.

**Capture date of videos**: MP4 stores UTC without a zone. Sony adds the local time with its offset, which is used. Otherwise the local time comes from the file name when it follows a known pattern (`VID_20261116_122126.mp4`) and agrees with the UTC value to within a time zone; failing that, the server's time zone is assumed and the date is marked as uncertain.

**Files without any metadata**, such as the sample JPEG XL files, go to "Undated".

**Keywords** (IPTC and XMP, as written by Lightroom) become `Keyword` refs with the `metadata` origin (D19). The admin can then turn `Keyword/Japon` into `Country/Japon` once, by changing its type or by a merge: the mapping table below makes later imports follow. Keywords are read flat; the Lightroom keyword hierarchy is not.

`Camera` and `Lens` refs go through a **mapping table** from raw EXIF value to ref: `NIKON CORPORATION` plus `NIKON D850` gives `Camera/Nikon D850`. Renaming or merging the ref updates the mapping, so later imports follow the correction, and a deleted ref is not created again. The same phone can have two names: the samples give `Xiaomi 14` in photos and `23127PN0CG` in videos. Coordinates could later suggest `Country` and `City` from an offline place database, without sending positions to a third party.

**Backup**: a scheduled consistent copy of the database. Generated images can be rebuilt. raidz1 survives the loss of one disk, but not a deletion, a theft or a fire: the database copy, like the originals, should also go to another machine.

### 7.7 Installation on ZFS

Recommendations for the installation guide, not requirements of the application:

- **Separate datasets** for the originals (mounted read-only in the container), the database and the generated files. Only the database needs frequent snapshots, and the generated files need none.
- **The database on an SSD if there is one**: raidz1 is good at reading large files, less so at many small writes. Otherwise, a dataset with a small `recordsize` (16K to start with, to be measured).
- **The database file and its write-ahead log in the same dataset**, so that a snapshot captures both at the same instant.
- **An unmounted dataset looks like an empty directory**, which is exactly the case where section 7.2 suspends the scan.
- ZFS uses free memory as a cache, so the workers' memory limits (section 4.1) must leave room for it.

## 8. Authentication and share links

### 8.1 Admins

An `Account` is separate from its sign-in methods. Each method implements one `IdentityProvider` interface which returns a proven `(provider, subject)` pair; `AccountIdentity` links it to an account. Everything after that (session, rights) is common.

| Provider | Phase | Notes |
| --- | --- | --- |
| Password | 0 | Argon2id, rate limited; also the rescue method |
| Cloudflare Access | 0 or 1 | Token in the `Cf-Access-Jwt-Assertion` header: check signature against the team's published keys (they rotate), `iss`, `aud`, `exp` and `nbf`. The email header alone proves nothing |
| Passkey | 1 or 2 | Bound to the domain name: changing it invalidates every passkey |
| Google, Apple | Later | OpenID Connect |

- **An unknown identity never creates an account.** Admins are created by a command on the server (`photodyssey account create`); inviting one from the interface comes later. Being accepted by Google is not being an admin.
- All admins have the same rights. Changes record their author.
- Session: random 256-bit token in a `Secure`, `HttpOnly`, `SameSite=Strict` cookie, only its hash stored. Writes also check the `Origin` header.
- Providers are enabled in the configuration. The server refuses to start if none is.

**Deployment behind Cloudflare.** Guests have no Cloudflare identity, so the share side must stay public. The recommended setup is **two host names** to the same server: an admin one protected by Access, and a guest one without Access. When `PHOTODYSSEY_SHARE_BASE_URL` names another host than the admin one, admin routes and pages answer only to the admin host name; every other `Host` gets guest routes alone, whatever a proxy says in other headers. A mistake in the Cloudflare rules then cannot expose the admin interface. A single host name with a bypass rule on the share paths remains possible. The server listens only on the local interface or the tunnel's network, and trusts the client address header only from the tunnel.

Cloudflare caches some file extensions by default, including `.jpg`. Image addresses therefore have no extension and are sent as `Cache-Control: private`.

**Risk with Cloudflare's terms.** On Free, Pro and Business plans, they require a paid service to serve video through the content delivery network, and reserve the right to limit an account that serves "a disproportionate percentage of pictures". A photo application is exposed to this, and video more so. The application must therefore **never depend on Cloudflare**: Access is one identity provider among others, and the guest host name can be served another way (a reverse proxy at home, or a small rented server linked by a private tunnel). The user accepts this risk (D17). In practice, the public base URL of shares is a plain configuration value, and changing what serves it requires no code change.

### 8.2 Share links

The address is `/share/{shareLinkIdentifier}#{secret}`.

1. The secret is 256 random bits, encoded with `data_encoding::BASE64URL_NOPAD`. In the URL fragment, it stays out of access logs and `Referer` headers.
2. The frontend exchanges it for an `HttpOnly` cookie limited to that link, then removes it from the address bar.
3. Revocation and expiry are checked on every request. A password on top of the secret is not planned: it would travel with the link.
4. Only the hash is stored: the address is shown once, and can be replaced by a new one, which ends the previous one and its sessions.
5. An unknown, revoked or expired link, or a wrong secret, all give the same answer.
6. To preview, an admin gets a guest session of that link, on the admin host name, and opens the same page as a guest.

**What is shared.** Any ref, typically an album. A ref can have several links, each with its options, a name for the admin ("Family") and an optional expiry. To share a selection, attach it to an album; sharing a fixed list may come later.

- Sharing a ref covers its descendants: sharing `Voyage Japon 2026` shares its sub-albums.
- The share is **live** (D13): adding a photo to the album publishes it, removing it withdraws it. The interface shows a "shared" mark on such refs and says so when photos are attached.
- Only `manual` attachments count (section 3.4).
- A photo can be marked **never share**, which wins over everything. The mark counts as an annotation: removing a source directory warns before losing it.
- **What would publish more than expected is announced**: refs that are shared, or inside a shared one, carry a mark wherever they are chosen (attaching, moving, merging), and the result of an attachment names the shares it reached.
- **Merging or deleting a shared ref revokes its links**, after a warning: following the merge would publish the photos of the other ref.

| Option | Default | Effect when on |
| --- | --- | --- |
| `include_captions` | On | Captions, and the text of the shared refs. When off, refs that a photo only carries through its caption are left out too |
| `include_ref_texts` | Off | Text and cover of the other visible refs (places, people...). Off because such a text may have been written for oneself; the share screen says which refs have one |
| `include_capture_date` | On | Date, chronological order, date tree |
| `include_camera_metadata` | Off | Exposure settings, and the `Camera` and `Lens` refs |
| `include_location` | Off | Coordinates. `City` or `Place` refs are annotations: they follow the visibility of their type |
| `allow_original_download` | Off | Original file, **with its embedded metadata**; the interface warns about location |

## 9. Guest view and isolation

### 9.1 The share is a small library

A guest browses the shared photos as if they were the whole library (D14). In a shared `Album/Japan 2026`:

- `Person/Alice` is a real link. It shows the photos of Alice **in this album**;
- `[[City/Tokyo]]` in a caption leads to the shared photos of Tokyo;
- the left panel lists the dates, people and cities of these photos, with counts limited to them.

**Visible refs** are those carried by at least one shared photo, and their ancestors. Since a link in a caption makes its photo carry the ref, links in captions always lead somewhere.

**The cases that remain:**

| Case | Behaviour |
| --- | --- |
| A shared text mentions a ref that no shared photo carries, for example the album text mentions Bob, who is in no photo | Shown as plain text (its label, or its bare name without its parents), without link. The same for any reference that is not a visible ref, whether or not it exists, so that a text reveals nothing |
| Text of a ref that is only visible, not shared: the description of `Person/Alice` | **Not sent unless the link says so** (`include_ref_texts`): it was written about Alice in general. Guests see her name, her visible ancestors and her photos |
| Other albums containing the same photos | **Not shown** (D16): the name of another album says something about the rest of the library. Only the shared album and its sub-albums appear, without the parent album |

**An ancestor that guests may not see is skipped**: a place inside a private album appears under the nearest ancestor they may see, or alone. A cover is sent only if it is itself a shared photo. The order and grouping are those of the shared ref; a guest can change them in their own browser.

To make the last rule general, each ref type has a `visible_to_guests` setting: on for all types except `Album`. An admin can turn it off, for example for `Keyword` if tags serve as private working notes. A ref of such a type is absent from lists and tags, and plain text in a caption.

**Consequence to know:** sharing an album shows the names of the people annotated in it, and its tags. The share screen lists them before creation.

**A share is something to show**, not a tool. There is no application banner: one toolbar, without frames, holds the menu of the left panel, the trail, order and grouping, and a gear for theme, language and region. A large photo carries at its bottom, for admins too, its deepest refs (a ref above another one is left out, as are cameras, lenses, the shared ref and the refs of the view), each with its parents in lighter text, and its caption. Above the grid, guests see the refs found in the photos of the view (`/view-refs`), folded by type with their number: the way deeper on a phone.

### 9.2 Isolation

The rule: **a guest response depends only on shared photos, their visible refs and the shared texts.**

| Possible leak | Protection |
| --- | --- |
| Direct access to a photo, video or image file | Membership checked on every request; unknown and forbidden give the same 404 |
| A ref outside the share | Same 404, even if it exists in the library |
| Trees, counts, search, backlinks | Computed from the share only |
| Aliases, missing files, source paths, authors, ratings | Never sent |
| Generated images and videos | No metadata |
| Originals, when allowed | A neutral file name, no modification date in the headers; the content is the file itself, with the metadata it holds (a rating written by Lightroom included) |

**Enforcement in the code:**

- Separate route trees, handlers and **response types**: `GuestMediaItem` is not `AdminMediaItem` with empty fields.
- `GuestScope` can only be built by the guest authentication layer. Guest storage functions require it and always filter by it.
- An admin session is ignored on guest routes, so the preview shows exactly what a guest gets.

**Known limit**: what is written in a shared caption is read by guests. Nothing filters a name typed as plain text.

## 10. Internationalisation

- **Two settings**: `language` (`fr`, `en`) and `regionalFormat` (`fr-FR`, `en-GB`, `en-US`...), because weeks start on Sunday in `en-US` and Monday in `en-GB`. The first day of the week can be overridden. Defaults come from the browser; saved with the account, or in the browser for a guest.
- **Messages**: `fr.json` and `en.json`, explicit keys, ICU plurals, always delivered together. Continuous integration checks identical keys and forbids literal text in components.
- **Order of precedence**: account, then the choice kept in the browser, then the browser's languages, then English.
- **Language and region that differ** (French interface, `en-US` format): dates written in words use the language with that region, numeric dates use the regional format as it is.
- **Theme**, next to these settings: dark (default), light or follow the system. It belongs to the device, so it is kept in the browser and not with the account. The full-page viewer is always black.
- **Dates**: one `localization/` module wraps `Intl` and `@internationalized/date`. It handles partial dates ("juillet 1987") and the month names of the date tree. Date entry uses segmented fields; the API uses ISO dates.
- **Ref types** are translated (section 3.3). **Ref names** are user content and are not, but aliases let `Japan` and `Japon` find the same ref.
- **Sorting** ignores case and accents, with numbers in natural order (`jour 2` before `jour 10`).

## 11. Interface

```
+---------------------------------------------------------------+
| Toolbar: panel buttons, trail, order and grouping             |
+--------------+---------------------------------+--------------+
| Left panel   |  Text of the current ref        | Right panel  |
| (navigate)   +---------------------------------+ (edit)       |
| > Dates      |                                 | Caption      |
|   > 2026     |     Grid  or  full page         | Refs         |
|     > July   |                                 | Date         |
| > Album      |                                 | Metadata     |
| > City       +---------------------------------+              |
| > Person...  |  Film strip                     |              |
+--------------+---------------------------------+--------------+
```

- **Left panel, navigation**: the directory tree (admins only), the `Year / Month / Day` tree, then one section per ref type, each expandable, with counts (section 11.2). Every section is folded at first. Choosing an entry filters the grid. Section 11.1 describes how views combine.
- **Centre**: grid with thumbnail size control, or full page with film strip. A ref's text and cover appear above the grid. On a photo shown large, a ref that has a text, in the caption or listed under it, is followed by a speech bubble sign: hovering the ref or this sign shows the text (for an admin, above the two choices of section 11.1).
- **Information on a large photo**, for admins and guests, three modes in turn: caption and refs (with the stars for admins); the same and a line for the shot (date and time, camera, lens, exposure), limited for guests to what the share sends; or the photo alone, the controls put away too until a tap or a click. `I`, a button among the controls and the settings change it; it is a preference of the device (for guests, of each link).
- **Right panel, editing**: applies to the whole selection. For several photos it distinguishes refs carried by all from those carried by some. Hidden tags are listed here.
- **Toolbar**: spans the whole width. The panels open below it and never narrow it.
- Both panels and the film strip fold; their state is remembered.

### 11.1 Going deeper or sideways

The current view is a list of steps, shown as a trail above the grid and kept in the URL:

`Library > Album/Japan 2026 > Person/Alice > City/Tokyo` shows the photos that match all of them. A directory or a date is a step too, at most one of each, before the refs.

**Directories** are those of the source directories that hold indexed photos, shown under the name of each source, not its full path. A directory holds the photos that have a file present in it or below it; a photo with copies in two places is in both. In the address and the API the step is `folder={source directory}/{path}`, read by admin routes only: a filtered selection carries it too, so that "select all" acts on what is shown.

- **Deeper, the default**: clicking a ref in a caption or beside a photo adds a step. Same behaviour as for a guest.
- **Sideways**: hovering over a ref (long press on a phone) shows both choices with their counts: "Here: 12" and "Whole library: 340". Alt + click goes straight to the whole library.
- **Every step can be removed.** Removing `Album/Japan 2026` from the trail turns "Alice in Japan" into "Alice everywhere", with the selected photo still in view when it is part of the result.
- The left panel starts a new view; Command or Control + click adds a step instead.
- Browser Back returns to the previous view and scroll position.

For a guest the first step is the share itself. It cannot be removed, and there is no "Whole library" choice: the same component serves both modes.

### 11.2 Ref sections in the left panel

```
> Country                     > City                      > Place
  > France                      > Paris    France           Le Marais   Paris, France
    > Paris                       Le Marais                 Shinjuku    Tokyo
        Le Marais               > Paris    USA
  > Japan                       > Tokyo    Japan
    > Tokyo                         Shinjuku
        Shinjuku
```

- **A section lists every ref of its type that has no ancestor of the same type.** `Place/Shinjuku` is therefore at the first level of Place although it is nested in a city, while a sub-album stays under its album.
- Expanding a ref shows its children, whatever their type. The same ref can thus be reached by several routes: it is one ref, with one count, and every visible occurrence is highlighted when it is selected.
- **The direct parent is shown beside the name**, in a discreet style. If two refs of the section still look the same, more ancestors are added until they differ. The tooltip gives the full path. Under its own parent, a ref shows only its name.
- The same labels are used in completion and in search results.
- Long sections have a filter field, which also searches aliases and parent names, and only visible rows are rendered.
- For a guest, only visible refs appear, in the sections as in the parent labels.
- A context menu (right click, long press or menu key) creates a ref inside this one, edits, merges or deletes it. Sharing joins it in phase 3.

### 11.3 Keyboard

| Key | Action |
| --- | --- |
| Arrows | Previous, next photo; in the grid, also up and down |
| Shift + arrows | Extend the selection |
| `G` | Grid |
| Enter or Space | Full page; on a video in full page, Space plays it |
| `F` | Full screen, and back |
| `I` | On a large photo: change what is shown on it |
| Tab | Show or hide the panels |
| Escape, or Command or Control + `D` | One step back: full screen, full page, grid, empty selection |
| Command or Control + `A` | Select all |
| `R`, `C`, `N` | Attach a ref, edit the caption, create a ref |
| `0` to `5` | Rate, or remove the stars |
| Command or Control + `Z` | Undo the last operation |
| `?` | List the shortcuts |
| Command or Control + `P` or `F` | Search for a ref or a directory |
| Shift + `F`, or `/` | Filter the view by a ref |

**Search** looks for refs by name or alias, and for directories by their own name (in the folder tree already loaded, ignoring case and accents); choosing one shows it in the whole library, the header of a ref unfolded. It answers wherever the focus is, in place of the browser's print and find, except over another dialog. It is for admins; full-text search comes in phase 4.

**Filtering** offers the refs carried by the photos of the view, with their counts there, and adds the chosen one as a step, as a click on a ref beside a photo does. A button beside the trail opens it too. The server does the matching (`search` of `/selection-summaries`), since a summary lists at most 200 refs. It is for admins.

**Rating keys** are recognised by their place on the keyboard, not by the character they give: on an AZERTY keyboard the row gives `& é " ' ( à` without Shift. Those of the number pad work too, while they give digits.

**Conflict to handle**: in a web page, Tab moves the focus and Space presses the focused button; keyboard and screen reader users depend on both. The shortcuts therefore apply **only when the focus is in the photo area**. A grid with the focus nowhere counts as such, Tab excepted: choosing a ref or closing what had the focus must not silence the keys. In panels, dialogs and text fields the keys keep their usual role, `F6` moves between areas, and buttons can do everything that shortcuts do. Letters are inactive while typing.

### 11.4 Annotating

Select photos, press `R`, type `jap`, Enter: the ref is attached to all, with an "Undo" notice. Completion searches names and aliases of all types, shows the parents to distinguish homonyms, puts recent refs first and ends with "create". Dragging photos onto a ref in the left panel does the same.

**Creating refs** never changes the view: a new ref is empty, and going to it would lose the context. `N` opens the creation dialog, which can stay open to add several refs of the same type under the same parent. Creating from `R` offers the type and an optional parent.

**Emptying the selection** in the grid: Escape, a click in the grid beside the photos, or a click in the ref header outside its controls.

**With nothing selected**, the right panel describes the view itself: number of photos, dates, and the refs they carry with their counts, each of which goes deeper.

**Capture date**: "Change the date" in the right panel, for one photo or a selection, opens a dialog that adds time, subtracts time, or sets the date and time. A photo without a date can only be given one.

**Rating**: admins see the stars on the thumbnails and on a large photo, and set them in the right panel, for one photo or a selection, or with the keys. Next to order and grouping, a control narrows the view to at least a number of stars; it is a step of the trail (`rating=3` in the address and the API, admin routes only) and combines with the others.

**Notices** of successful operations disappear after a few seconds; failures stay until closed.

### 11.5 Order and grouping

Photos are shown newest or oldest first, grouped by month, by day or not at all. Each ref type has a default (albums: oldest first; others: newest first; by month) and each ref can depart from it. In a trail, the last ref decides. This is stored on the server, so that a shared album is seen as its author arranged it. For the library and dates, it is a preference of the device. Undated photos always come last.

Regrouping keeps the photos in sight where they are; changing the order follows the current photo.

**Missing originals**: on the grid, a photo whose original is found nowhere (every known file is `missing`) carries a thin red crossed circle at its top left, moved aside when it is selected. A toggle next to order and grouping narrows the view to them; it is a step of the trail (`missing=true` in the address and the API, admin routes only) and combines with the others. A directory view never shows them, since a directory only holds present files. Guests are told nothing.

**On the grid**, admins see on each thumbnail a sign for every type of ref the photo carries, cameras and lenses apart; the listing of a month gives those types. **Missing annotations**: when at least a given share (80 % at first) of a view of five photos or more have a ref of some type (cameras and lenses apart), the others carry a warning sign at their top right, naming what they lack. A parent counts for its type: a photo of a city has its country. Next to order and grouping, a toggle turns the signs off and a slider sets their sensitivity, from 95 to 50 % (not offered on phones); both are preferences of the device. The server computes the share of each type over the whole view and returns it with the timeline; guests get none.

**Choosing another view in the left panel** keeps the photo in view, and its selection, when the new view holds it.

### 11.6 Guest and mobile

Guests get the same navigation with everything folded and no editing. The film strip remains available.

On a phone, for guests and admins:

- edge-to-edge grid, pinch to change its density, date scrubber on the side;
- tap to open, swipe between photos, pinch and double tap to zoom, swipe down to close; the system Back button closes the photo;
- panels become a drawer (navigation) and a bottom sheet (information, or editing for admins); a long press starts a selection.

**Fluidity criteria**, checked on a real mid-range phone over a mobile network: no visible stutter while scrolling 10,000 photos; an already loaded neighbour appears immediately on a swipe; a placeholder is always shown, never a blank area. Means: tiny placeholders, neighbours loaded in advance, off-screen requests cancelled, images decoded outside the main thread, long browser cache on image addresses that change with their content. The home connection's upload speed is the likely limit, which is why image weight matters.

The guest interface is a separate, lighter bundle, built apart (`share.html`). The build fails if it contains an admin address or the text editor. Shared components reach the API through a `LibrarySource` that each application provides.

```
frontend/source/
  application/    entry points, routes, providers
  features/       library, viewer, navigationTrail, refs, captions, sourceDirectories, shareLinks
  guest/          guest entry point; may not import admin features (lint rule)
  components/     shared, without business logic
  localization/   messages, settings, dates
  generated/      API client, never edited by hand
```

## 12. Testing

| Level | Tool | Focus |
| --- | --- | --- |
| Domain and markup | Rust tests, `proptest` | Ref syntax and escaping, paths, rename, move, partial dates |
| Formats | Sample files: HDR JPEG, HEIC, Live Photo, HEVC video, damaged files | Gain map kept, metadata removed, workers contained |
| Indexing | Temporary directories | Every row of section 7.2, the unmounted disk above all; sources are never modified |
| Storage and API | Temporary database | Migrations, conflicts, undo |
| Authentication | Test keys | Expired, badly signed or wrong-audience tokens are refused |
| **Guest isolation** | Dedicated suite | Section 9 |
| Scale | Synthetic library of 300,000 photos | Timeline, trees, counts and search response times |
| Frontend | Vitest, Testing Library | Dates in `fr-FR`, `en-GB`, `en-US`; shortcuts and focus |
| End to end | Playwright, desktop and mobile sizes | Index, annotate, share, open as guest, revoke |

The guest isolation suite blocks a merge:

1. **Marker test**: all names, texts, paths and metadata outside the share contain a unique marker; it must appear in no guest route. A new guest route without a test case fails.
2. **Comparison test**: two libraries that differ only outside the share give identical guest responses.

## 13. Delivery plan

Each phase is usable, in both languages, with its tests.

| Phase | Content | Done when |
| --- | --- | --- |
| 0. Foundation | Both projects, continuous integration, language settings, accounts, password sign-in, `IdentityProvider` interface | An empty application runs in both languages |
| 1a. Library | Source directories, scanning, metadata, generated images with HDR, video posters, date tree, grid, full page, film strip, keyboard, mobile viewer | A real library can be browsed |
| 1b. Moving pictures | 1080p videos on demand, motion clips, container image | Videos can be watched from outside |
| 2. Refs | Types, hierarchy, attaching to a selection, captions, `Camera` and `Lens`, ref texts, undo, navigation trail, ref merging | Photos can be organised with refs |
| 3a. Sharing | Share links, guest projection, guest interface, separate guest host name, isolation suite | An album can safely be sent to someone |
| 3b. Cloudflare Access | Identity provider that checks the Access token | An admin accepted by Access signs in without a password |
| 4. Comfort | Search, passkeys, missing file relocation, list of unused refs | |
| Later | Favourites or rejects, Google and Apple sign-in, MCP server, place suggestions, map, rectangles on photos (faces), links to a photo or a day | On request |

`MediaItem`, `MediaFile`, ref paths and `GuestScope` are designed from the start, because changing them later is costly.

## 14. What was verified

**Verified** on 2026-12-23 against crates.io, npm, published packages or official documentation: the versions of section 4; the conflicts involving `sqlx`, `rusqlite` and `typescript-eslint`; FTS5 and its accent removal; the first day of the week in the three regional formats; and, for Cloudflare, the token header and required checks, the existence of bypass rules, default caching of `.jpg`, respect of `private`, and the terms on video and pictures (version of 2026-12-14).

**Prototype** on 2026-12-23, with `libvips` 8.19.0, `ffmpeg` 9.1 and ExifTool on three JPEG, two HDR JPEG XL and three MP4 files: HDR JPEG XL to gain-map JPEG, highlights kept (peaks of 11 and 7 times standard white after a round trip); an ordinary `libvips` resize of a gain-map JPEG keeps the map; the standard image looks right; reading of HEIC, on a file we wrote ourselves; extraction of the clip of a motion photo; posters of rotated videos; removal of positions from images and videos.

The user confirmed the HDR look in Chrome on an HDR screen. A real HEIC file from an Android phone is read and converted correctly.

**Phase 1a**, on the same files and on synthetic libraries of 300,000 items on a recent Mac: date tree and timeline in about 30 ms, a month of 5,000 photos in 22 ms, no dropped frames when scrolling in Chromium.

**Phase 2**, on a synthetic library of 300,000 items, 20,000 refs and 1.5 million attachments: a ref section in 18 ms, completion in 33 ms, attaching a ref to 50,000 photos in 1.5 s, a filtered timeline in about 10 ms for ordinary refs and 200 to 260 ms for a ref of 120,000 photos. Writing a caption on 50,000 photos, or renaming a ref mentioned in 50,000 captions, takes 6 to 8 s, during which other writes wait.

**Phase 3a**, on the same library: every guest request on a share of 5,000 photos under 60 ms; on a share of 120,000 photos, 0.9 s for the first request after a change and under 200 ms afterwards, 2 s for the preview shown to the admin. Fifteen deliberate errors in the projection were tried against the isolation suite; it caught fourteen, and the missing case was added.

**Known limits**: an image that a guest has already seen can stay in their browser cache after a revocation; HDR HEIC files from an iPhone are shown in standard range; a turned gain-map JPEG loses the camera's own standard rendition; a separate dataset unmounted *inside* a source directory makes its photos `missing` until it returns, without losing anything.

**Not verified**: real phones, Safari and Firefox; gain-map JPEG files and HDR HEIC files from a phone, and Live Photos (no sample yet); conversion speed on the target server; that these libraries work together (nothing has been compiled); every estimate of time and size in section 7; the exact Access settings for two host names; which browsers display HDR JPEG in HDR; how strictly Cloudflare applies its terms to a small personal site; the quality of the candidate mobile viewers. Comparisons with alternatives come from general knowledge.

## 15. Open questions

None of these blocks the start of development.

1. **Tags without a type**: should `#sunset` be accepted as `#Keyword/sunset`?
2. **Guests**: strictly read-only, or able to comment or mark favourites?
3. **Order in an album**: ascending or descending is settled (section 11.5); can it also be arranged by hand?

**Can wait:** favourites and rejects, and a longer description. Each is a separate addition (a column or a table) that changes nothing else.
