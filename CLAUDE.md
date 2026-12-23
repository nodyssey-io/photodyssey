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

No code has been scaffolded yet. Add the build, lint and test commands here (including how to run a single test) once they exist and have been run.

## Agent workflow

- The main agent runs on **Opus 5.6** and handles planning and high-level thinking: architecture, technology choices, UX.
- Coding tasks are delegated to **Sonnet 5.6** agents (`model: "sonnet"`): two when the work splits into independent parts, one when it is a single task.

## Git workflow

- Work directly on the `main` branch.
- At the end of each task, commit and push automatically, without asking first.

## Code rules

- Code and comments are written in English.
- Avoid abbreviations. Names may be short but must be explicit; only trivial cases are exempt, such as `i` for a loop counter. `ref` is accepted as product vocabulary.
- Every user-facing part of the frontend is internationalised and localised in French and English, at all times. No hard-coded user-facing strings.
- Dates and calendars follow the locale, in particular the first day of the week and the date display format.
