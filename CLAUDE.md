# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project

Photodyssey is a web application to organise and annotate a photo collection with the concepts of Obsidian, Logseq and similar tools (links and references). The backend is written in Rust, the frontend in TypeScript with React.

Core concepts:

- Everything is organised with **refs**: a `ref_type` and a `ref_name`, written `[[ref_type/ref_name]]` as an inline link, or `#ref_type/ref_name` / `#[[ref_type/ref_name]]` as a tag that is not shown in the text.
- Original photos are indexed in place. They are never copied, modified, moved or deleted; only generated viewing copies are written.

It has two modes:

- **Admin** (there can be several): sees and annotates everything.
- **Guest**: sees only a subset of the images, reached through a share link.

The guest restriction applies to everything derived from a photo too (annotations, links, backlinks, search results, counts), so it must be enforced by the backend.

## Architecture document

`docs/ARCHITECTURE.md` is the reference for architecture, technology choices and UX. Read it before designing or implementing anything, and update it in the same change whenever a decision is made or altered.

## Commands

Run from the repository root; `just` lists every recipe.

- Media tools, needed by the server and its tests: `brew install vips ffmpeg exiftool jpeg-xl` (`vips` 8.19 or later).
- `just install`: install the frontend dependencies.
- `just create-account <username> "<display name>"`: create an admin in `.development-data/` (asks for a password of at least 12 characters).
- Settings: `PHOTODYSSEY_*` variables, from the environment or a `.env` file at the root (the environment wins). `.env.example` describes them all; a test checks that it stays complete.
- `just backend` and `just frontend`, in two terminals: development servers. `just backend-release` runs an optimised build. `just backend <directory>` limits where photos can be indexed (home directory by default). Open http://localhost:5173, not `127.0.0.1`: the backend refuses writes from any other origin.
- `just phone <directory>`: serves the built application to the local network, to try it on a real phone.
- `just check` (or `just check-backend`, `just check-frontend`): formatting, lint, tests and build, as in continuous integration.
- `just end-to-end`: browser tests against the real backend.
- `just format`: format everything.
- One backend test: `cd backend && cargo test <part of its name>`.
- One frontend test file: `cd frontend && npm test -- source/localization/dates.test.ts`.

Two kinds of generated files are committed and must be refreshed in the same change:

- `just generate-client` after any API change: `frontend/openapi.json` and `frontend/source/generated/` come from the Rust types.
- `just prepare-queries` after any change to a query or migration: `backend/.sqlx/` lets the crate compile without a database.

## Agent workflow

- The main agent runs on **Opus 5.6** and handles planning and high-level thinking: architecture, technology choices, UX.
- Coding tasks are delegated to **Sonnet 5.6** agents (`model: "sonnet"`): two when the work splits into independent parts, one when it is a single task.

## Git workflow

- Work directly on the `main` branch.
- At the end of each task, commit and push automatically, without asking first.

## Code rules

- Code and comments are written in English.
- Avoid abbreviations. Names may be short but must be explicit; only trivial cases are exempt, such as `i` for a loop counter. `ref` is accepted as product vocabulary.
- Tests generate the media they need. Never commit or describe the user's own photos.
- Raise `RENDERING_VERSION` (`backend/src/imaging`) when generated images change: existing libraries are then rendered again.
- Every user-facing part of the frontend is internationalised and localised in French and English, at all times. No hard-coded user-facing strings.
- Dates and calendars follow the locale, in particular the first day of the week and the date display format.
