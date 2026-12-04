# Plinth Product Blueprint

English | [简体中文](./PRODUCT.zh-CN.md)

A local-first, native Rust Markdown writing and personal knowledge workspace.

## Core Principles

- **Plain text as single source of truth**: Clean `.md` files; content state stored in or derived live from text; configs and metadata externalized and resilient to external edits.
- **Semantics over styling**: Restrained defaults, focus on writing.
- **Transparent rules, immediate feedback**: Predictable WYSIWYG, no black-box heuristics.
- **Speed and reliability first**: Instant launch, responsive typing, CJK-friendly, zero data loss, scales cleanly.
- **Human thinking sovereignty**: Assist thought, never replace it.

## What We Build

- **Real filesystem**: Plain folders on disk, compatible with cloud drives, Git, external editors, and AI tools.
- **WYSIWYG Markdown**: Single-view live typesetting with callouts, tables, LaTeX, Mermaid, YAML properties, `[[WikiLink]]`, CJK IME, and high-fidelity paste.
- **Lightweight organization & search**: Millisecond full-text search; filtering, sorting, view switching, and plain `.md` templates via YAML properties, timelines, and backlinks.
- **Local reference previews**: Read-only previews for images, SVG, PDF, `docx`, `xlsx`/`csv`, and JSON.
- **Two-tier themes & typography**: Curated default and classic themes out of the box; deeper styling via open config directories.
- **External AI channel & attribution**: File-based and headless CLI collaboration, with visual distinction between human writing, AI assistance, and external quotes.

## What We Don't Build

- Accounts, proprietary formats, or cloud lock-in.
- Relational databases, team permissions, or multiplayer editing.
- Per-span styling overrides or bloated toolbars outside Markdown semantics.
- Handwriting, infinite whiteboards, heavy PDF annotation, or task calendars.
- Heavy plugin setups or upfront configuration.
- Built-in chat panes, intrusive AI buttons, or pop-up ghostwriting.

## Scope & Decision Rules

Universal product capabilities are welcome; specific personal methodologies (GTD, Zettelkasten, project management) are not built into core. Every new feature must satisfy all four:

1. Preserves `.md` purity;
2. Adds no startup or typing friction;
3. Is a universal core capability, not a specific methodology;
4. Cannot be solved more cleanly by external tools or configuration.

---

> **Note:** This blueprint is a public statement of Plinth's current direction and default guardrails, not an immutable contract. As the product evolves and real-world needs change, we are not bound rigidly by every item here and may revise, grant exceptions to, or retire any rule when justified.
