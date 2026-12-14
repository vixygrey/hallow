# ADR-0001: Hallow records its design decisions as numbered ADRs

**Status:** Accepted
**Date:** 2026-12-14

## Context

Design decisions made in chat, in issues, or in someone's head get lost, and agents working in the repository cannot see them.
Code alone shows what was built, not why, or what was ruled out.

## Decision

Every design decision is written down as a numbered record in `docs/decisions/`, using [0000-template.md](0000-template.md).
An accepted record's substance never changes; a new record supersedes it, and the old one is marked `Superseded by ADR-NNNN`.
The [index](README.md) lists every record with its current status.

## Consequences

Agents and people can find why the project works the way it does before changing it.
Writing a record takes time, and a decision that skips one is invisible to the next contributor.
