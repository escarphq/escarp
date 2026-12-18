# Contributing to Escarp

Thank you for helping build Escarp. This guide describes how to set up the
project and what a change needs before it can be merged. The
[README](README.md) covers configuration and the current project status.

## Development setup

You need Rust (rustup installs the toolchain pinned in `rust-toolchain.toml`),
Node.js 22.17 or newer, pnpm 9.7 or newer and Docker with Docker Compose.

```sh
cp .env.example .env
docker compose up -d postgres
cargo run --package escarp_api
pnpm install
pnpm dev
```

Alternatively, `docker compose up --build` runs the whole stack in containers.

## Repository layout

- `escarp_api/` is the HTTP API, a Rust modular monolith built with Axum and
  SQLx.
- `escarp_app/` is the SvelteKit web application.
- `migrations/` contains the PostgreSQL migrations, applied at API startup.
- `escarp_docs/` contains technical documentation, including the architecture
  notes in `escarp_docs/architecture.md`.

The API is organized by business domain, such as `accounts/`. A domain owns its
validation, business logic and persistence, and its `mod.rs` re-exports the
types and operations other code may use. Subdomains and repositories stay
private to their domain, so other modules call domain operations instead of
running queries. HTTP handlers only translate requests and responses, and
operations that must succeed together run in a transaction.

The web application keeps reusable UI components in `src/lib/components/` and
design tokens in `src/lib/styles/`. Feature-specific code belongs in its own
directory under `src/lib/features/` and moves to a shared directory only once
several features use it. Use the existing design tokens instead of hardcoded
colors, spacing or typography.

Add directories, modules, dependencies and abstractions only when they serve
actual functionality, not anticipated needs.

## Code style

- Write code, identifiers and documentation in English.
- Prefer simple, explicit code. Avoid wrappers, global state and hidden side
  effects.
- Choose names that state intent, such as `publish_article_revision` rather
  than `process`. Rust uses `snake_case` for functions and variables,
  `PascalCase` for types and `SCREAMING_SNAKE_CASE` for constants. TypeScript
  uses `camelCase`, with `PascalCase` for types and components.
- Avoid `unwrap` and `expect` in production code. Return domain-specific errors
  and keep internal details out of API responses.
- Start each source file with a single SPDX header, for example
  `// SPDX-License-Identifier: AGPL-3.0-only`.

Source files contain no comments. This covers inline, block and documentation
comments in every language, including SQL and configuration files. The only
exceptions are the SPDX header, directives that tools act on, such as `syntax=`
lines in Dockerfiles, JSDoc type annotations, lint suppressions and version
annotations on pinned GitHub Actions, and legally required notices.

Make code self-explanatory through names, types, structure and explicit
behavior; if code seems to need a comment, simplify it instead. Record security
invariants, concurrency guarantees and design decisions in
`escarp_docs/architecture.md`, and update it in the same change that affects
them. Migrations that have been applied keep their existing comments, because
editing them would change their checksums.

## Checks

CI runs the following, so run them locally before opening a pull request:

```sh
cargo fmt --all --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
pnpm check
pnpm lint
pnpm build
```

The Rust tests need a running PostgreSQL server and `DATABASE_URL`. Each
database test runs in its own temporary database.

Add tests for the behavior you change, especially permissions, authentication,
validation and database constraints, and add a regression test when fixing a
bug. Do not weaken or disable a failing test to get a change through.

## Database migrations

- Never edit a migration that has been merged. Change the schema with a new
  migration named `YYYYMMDDHHMMSS_description.sql` using a UTC timestamp.
- Preserve existing data and prefer backward-compatible changes. Discuss
  destructive changes in an issue first.
- Test a migration on a fresh database and on one that already contains data.
- Use foreign keys and constraints, and add indexes for actual query patterns.

## Branches and commits

Branch from `main` using `<type>/<scope>-<description>` in lowercase kebab
case, for example `feat/api-article-revisions` or `fix/auth-session-expiry`.

Commit messages follow [Conventional Commits](https://www.conventionalcommits.org/):
`type(scope): description`, in the imperative mood, lowercase, without a
trailing period and preferably under 60 characters. The types are `feat`,
`fix`, `refactor`, `perf`, `test`, `docs`, `build`, `ci`, `chore` and `revert`.
Use the most specific scope that fits, such as `api`, `app`, `auth` or `repo`.
Add a body only when the reasoning is not obvious from the change.

Each commit should be a coherent step that leaves the code working, with its
tests included. Do not force-push branches that others are reviewing.

## Pull requests

Keep a pull request focused on one objective and give it a Conventional Commit
title. Describe what changed and why in a short paragraph or a few bullets, and
mention migrations, breaking changes, security considerations or known
limitations when they matter for review. Test lists, CI results and file
inventories are already visible on GitHub and do not belong in the description.

Pull requests are merged with rebase to keep individual commits in the history.

## Sensitive information

- Never commit credentials, tokens, `.env` files or other local configuration.
  Document new settings in `.env.example` and the README instead.
- Do not log passwords, tokens or unnecessary personal data.
- Keep personal notes and editor or tool-specific files out of the repository.
  Use `.git/info/exclude` for local ignore patterns rather than `.gitignore`.
- Report security vulnerabilities privately as described in
  [SECURITY.md](SECURITY.md), never in public issues.

## License

Escarp is licensed under AGPL-3.0-only, and contributions are accepted under
the same license. Third-party assets such as fonts keep their own license,
which is stored next to them.
