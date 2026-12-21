# Contributing to Rhemon

Thank you for helping build Rhemon. This guide describes how to set up the
project and what a change needs before it reaches `main`. The
[README](README.md) gives an overview of the project and its current state,
and [SELF_HOSTING.md](SELF_HOSTING.md) describes the Docker Compose stack and
every configuration setting.

## Development setup

You need Rust (rustup installs the toolchain pinned in `rust-toolchain.toml`),
Node.js 22.17 or newer, pnpm 9.7 or newer (it switches to the version pinned in
`package.json`) and Docker with Docker Compose.

For a new setup, create a local configuration and start PostgreSQL in a
container:

```sh
cp .env.example .env
docker compose up -d postgres
```

`.env.example` only configures the Compose stack. Add these lines to `.env` for
an API that runs without a container:

```sh
DATABASE_URL=postgres://rhemon:rhemon@localhost:5432/rhemon
RHEMON_PUBLIC_APP_URL=http://localhost:5173
RHEMON_MAIL_TRANSPORT=file
RHEMON_MAIL_FILE_DIRECTORY=mail-outbox
RHEMON_MAIL_FROM="Rhemon <noreply@localhost>"
RHEMON_EMAIL_VERIFICATION_HASH_KEY=<64 hexadecimal characters>
```

Generate the key with `openssl rand -hex 32`. Emails are then written to the
`mail-outbox/` directory instead of being sent. This `DATABASE_URL` connects as
the database administrator. If the API migrates the database of the Compose
stack this way, run the command in
[Database](SELF_HOSTING.md#database) before the API container starts again, so
that the API's role owns the new tables.

Then start the API and, in a second terminal, the web application:

```sh
cargo run --package rhemon_api
```

```sh
pnpm install
pnpm dev
```

The development server runs on `http://localhost:5173` and forwards `/api`
requests to `http://localhost:8080`; to use a different API address, set the
environment variable `RHEMON_API_URL` when starting it. Browsers may only sign
in from the origin of `RHEMON_PUBLIC_APP_URL`, and verification emails link to
it.

To try administrative features, grant your local account the administrator
role as described in
[SELF_HOSTING.md](SELF_HOSTING.md#first-administrator).

Alternatively, `docker compose up --build` runs the whole stack in containers,
as described in [SELF_HOSTING.md](SELF_HOSTING.md#running-with-docker-compose).

## Repository layout

- `rhemon_api/` is the HTTP API, a Rust modular monolith built with Axum and
  SQLx.
- `rhemon_core/` is the canonical article document model, a Rust library
  used by the API.
- `rhemon_app/` is the SvelteKit web application.
- `rhemon_docs/` contains the OpenAPI description of the API.
- `migrations/` contains the PostgreSQL migrations, applied at API startup.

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
behavior; if code seems to need a comment, simplify it instead. Migrations that
have been applied keep their existing comments, because editing them would
change their checksums.

## Checks

CI runs these checks, among others, so run them locally before you push to
`main` or open a pull request:

```sh
cargo fmt --all --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
pnpm check
pnpm lint
pnpm test
pnpm build
```

The Rust tests need a running PostgreSQL server and `DATABASE_URL`, for
example through `docker compose up -d postgres` and the values from
`.env.example`. Each database test runs in its own temporary database.

Add tests for the behavior you change, especially permissions, authentication,
validation and database constraints, and add a regression test when fixing a
bug. Do not weaken or disable a failing test to get a change through.

## Database migrations

- Never edit a migration that is on `main`. Change the schema with a new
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

## Integrating changes

During the pre-alpha, maintainers push directly to `main`; pull requests are
optional for them. This will be reconsidered before the private alpha.

- Develop on a branch, run the relevant checks and review the final diff. Have
  security-critical changes and migrations reviewed by someone else first.
- Rebase your unpushed commits onto the current `main` and push them without
  force. The history stays linear, without merge commits.
- Watch CI and CodeQL on `main` after the push, including new code scanning
  alerts, and fix or revert a failing change promptly.

If you do not have write access, open a pull request. Keep it focused on one
objective and give it a Conventional Commit title. Mention migrations, breaking
changes, security considerations or known limitations when they matter for
review; otherwise the description can stay empty. Pull requests are
squash-merged into a single commit titled after the pull request.

## Sensitive information

- Never commit credentials, tokens, `.env` files or other local configuration.
  Document new settings in [SELF_HOSTING.md](SELF_HOSTING.md); add them to
  `.env.example` only if a new installation has to set them.
- Do not log passwords, tokens or unnecessary personal data.
- Keep personal notes and editor or tool-specific files out of the repository.
  Use `.git/info/exclude` for local ignore patterns rather than `.gitignore`.
- Report security vulnerabilities privately as described in
  [SECURITY.md](SECURITY.md), never in public issues.

## License

Rhemon is licensed under AGPL-3.0-only, and contributions are accepted under
the same license. Third-party assets such as fonts keep their own license,
which is stored next to them.
