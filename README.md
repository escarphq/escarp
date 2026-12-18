<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset=".github/assets/banner-dark.svg">
    <img src=".github/assets/banner-light.svg" alt="Escarp. Every documentable subject has a place." width="100%">
  </picture>
</p>

<p align="center">
  <a href="https://github.com/escarphq/escarp/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/escarphq/escarp/ci.yml?branch=main&label=CI" alt="CI status"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-AGPL--3.0--only-555" alt="License: AGPL-3.0-only"></a>
  <img src="https://img.shields.io/badge/status-early%20development-c2410c" alt="Status: early development">
</p>

Escarp is an independent, open-source encyclopedia. It does not ask whether a
subject is notable enough, only whether it can be documented: anything that can
be described accurately and backed by sources has a place, regardless of its
popularity, commercial success or public recognition.

Articles in Escarp are designed documents. Authors decide how an article is
presented, while its content stays structured, accessible and searchable, and
every change remains visible in a transparent revision history.

> [!NOTE]
> Escarp is in early development. There are no releases and no public instance
> yet. Much of what this README describes is still being built; the
> [current state](#current-state) lists what already works on `main`.

## Principles

- **No notability threshold.** Contributions still have to meet quality,
  privacy and moderation requirements.
- **Transparent.** Edits are published immediately and recorded in an immutable
  revision history. Administrative actions are recorded in an audit log, and
  moderation will follow the same rule.
- **Open.** Free software under AGPL-3.0, with a public, documented API that
  first-party and third-party clients share. Encyclopedia content is intended
  to be published under CC BY-SA 4.0.
- **Private by design.** No advertising, no mandatory telemetry and no account
  required for reading.
- **Self-hostable.** A small installation runs on a single server with Docker
  Compose and does not depend on services operated by the Escarp project.
- **Accessible.** Semantic HTML, a consistent reader view and layouts that
  reflow on small screens and at high zoom levels.

## How articles work

Every article is stored in a canonical, versioned JSON document format that
belongs to no particular editor. It keeps content and presentation apart:
sections, headings, text, figures, facts and sources form the semantic
structure, and free layouts position those elements separately for each screen
size. The reading order, heading levels and citations therefore stay intact
however an article is designed, and readers can switch to a uniform reader
view at any time. On narrow screens, articles fall back to a flowing layout
unless they define one of their own.

Sources are stored as CSL-JSON, and reference lists are generated from the
citations in reading order. Each revision is a complete, immutable snapshot
with its author, timestamp, parent revision and schema version. A revision
based on an outdated version is rejected instead of silently overwriting
someone else's work.

## Studio, Console and the developer platform

**Escarp Studio** will be the editor for articles. It is planned with two modes
on one editor core: a simple editor for text, sources and corrections in
reading order, and a canvas editor for layers, free positioning and responsive
layouts, with collaborative editing in both. Studio is being designed; a
development prototype is used to evaluate its technical building blocks, and
no part of it is available yet.

**Escarp Console** will be the workspace for moderation and instance
administration. It is planned. The permission system it builds on, with
server-defined permissions, roles and an append-only audit log, already exists
in the API.

**The developer platform** will let others build bots, clients and integrations
on top of Escarp, with application registration, scoped bot credentials,
OAuth2, webhooks, WebSocket events and rate limits. It is planned. The first
endpoints of the versioned REST API are available and described in
[`escarp_docs/openapi.yaml`](escarp_docs/openapi.yaml).

## Current state

Available on `main`:

- **Accounts.** Registration with email verification, sign-in with a username
  or verified email address, server-side sessions with CSRF protection and rate
  limits, account settings for profile, password and sessions, public profiles
  in the API and recognition badges.
- **Permissions.** A server-defined permission catalog, roles with protection
  against privilege escalation, an append-only audit log and a server command
  that grants the first administrator.
- **Articles API.** Creating articles and publishing revisions, conflict
  detection for concurrent edits, paginated revision history, addressing by ID
  or slug, and per-account write limits.
- **Document model.** Parsing, validation and canonical serialization of
  article documents in `escarp_core`, including free layouts, citations and
  forward-compatible handling of unknown content.
- **Web application.** Homepage, navigation, light and dark themes, sign-in,
  registration, email verification and account settings, and an article reader
  with free layouts, table of contents, references and reader view.
- **Operations.** Docker Compose stack, CI for the API, the web application and
  the container images, and an OpenAPI description of the REST API.

Not available yet:

- The homepage and the reader only show sample articles in development builds;
  they are not connected to the articles API yet.
- Studio, Console and the developer platform.
- Search, media uploads, categories, discussions, watchlists, translations and
  change proposals.

Work in progress is tracked in
[open pull requests](https://github.com/escarphq/escarp/pulls).

## Technology

| Area             | Stack                                     |
| ---------------- | ----------------------------------------- |
| API              | Rust, Axum, Tokio, SQLx                   |
| Database         | PostgreSQL                                |
| Document model   | Rust (`escarp_core`)                      |
| Web application  | SvelteKit, Svelte 5, TypeScript, Vite     |
| Deployment       | Docker Compose, Caddy                     |

## Repository

```text
escarp/
├── .github/        CI workflow and README assets
├── escarp_api/     HTTP API (Rust, Axum, SQLx)
├── escarp_app/     Web application (SvelteKit, TypeScript)
├── escarp_core/    Canonical article document model (Rust)
├── escarp_docs/    OpenAPI description of the API
├── migrations/     PostgreSQL migrations, applied at API startup
├── compose.yaml    Development stack
└── Caddyfile       Reverse proxy for the development stack
```

Rust crates form a Cargo workspace and TypeScript packages a pnpm workspace.

## Getting started

Requirements:

- Rust (rustup installs the version pinned in `rust-toolchain.toml`)
- Node.js 22.17 or newer
- pnpm 9.7 or newer (switches to the version pinned in `package.json`)
- Docker with Docker Compose

### Docker Compose

```sh
docker compose up --build
```

Caddy serves the web application on `http://localhost:3000` and forwards
requests under `/api/` to the API, which is not exposed directly. Ports can be
changed through `ESCARP_APP_PORT` and `ESCARP_POSTGRES_PORT`.

The containers run a production build, so the homepage shows no sample
articles, and they send no email, so new accounts cannot be verified. Use the
native setup below to try the full sign-up flow.

### Native development

Start PostgreSQL in a container and create a local configuration:

```sh
docker compose up -d postgres
cp .env.example .env
```

`.env.example` writes emails to the `mail-outbox/` directory instead of sending
them, which needs a key for the delivery limits. In `.env`, set
`ESCARP_EMAIL_VERIFICATION_HASH_KEY` to a key from `openssl rand -hex 32`, and
add the address of the development server:

```sh
ESCARP_EMAIL_VERIFICATION_HASH_KEY=<64 hexadecimal characters>
ESCARP_PUBLIC_APP_URL=http://localhost:5173
```

Then start the API and, in a second terminal, the web application:

```sh
cargo run --package escarp_api
```

```sh
pnpm install
pnpm dev
```

The development server runs on `http://localhost:5173` and forwards `/api`
requests to `http://localhost:8080`; to use a different API address, set the
environment variable `ESCARP_API_URL` when starting it. Browsers may only sign in from the origin of
`ESCARP_PUBLIC_APP_URL`, which verification emails also link to.

### First administrator

Register and verify an account, then run the following on the server:

```sh
escarp_api grant-administrator <username>
```

With Docker Compose, run
`docker compose exec api escarp_api grant-administrator <username>`. The
command assigns the `Administrator` role, which holds every permission, and
also adds permissions to that role when an upgrade introduces new ones. It
refuses to complete an existing `Administrator` role that lacks permissions
while other accounts hold it.

### Checks

CI runs the following:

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

## Configuration

The API is configured through environment variables. Endpoints are documented
in [`escarp_docs/openapi.yaml`](escarp_docs/openapi.yaml). Health endpoints:
`GET /health/live` reports whether the process is running, and
`GET /health/ready` whether the database is reachable.

### Server and database

| Variable                                  | Default          |
| ----------------------------------------- | ---------------- |
| `DATABASE_URL`                            | required         |
| `ESCARP_API_BIND_ADDRESS`                 | `127.0.0.1:8080` |
| `ESCARP_LOG_FORMAT` (`text` or `json`)    | `text`           |
| `ESCARP_DATABASE_MAX_CONNECTIONS`         | `10`             |
| `ESCARP_DATABASE_ACQUIRE_TIMEOUT_SECONDS` | `5`              |
| `ESCARP_DATABASE_RUN_MIGRATIONS`          | `true`           |
| `ESCARP_TRUSTED_PROXIES`                  | none             |
| `RUST_LOG`                                | `info`           |

`ESCARP_TRUSTED_PROXIES` is a comma-separated list of IP addresses or networks
of reverse proxies. `X-Forwarded-For` is only evaluated for requests from these
addresses.

### Registration and password hashing

| Variable                                        | Default   |
| ----------------------------------------------- | --------- |
| `ESCARP_REGISTRATION_RESERVATION_HOURS`         | `24`      |
| `ESCARP_REGISTRATION_RATE_LIMIT_REQUESTS`       | `10`      |
| `ESCARP_REGISTRATION_RATE_LIMIT_WINDOW_SECONDS` | `3600`    |
| `ESCARP_REGISTRATION_CLEANUP_INTERVAL_SECONDS`  | `300`     |
| `ESCARP_PASSWORD_HASHING_CONCURRENCY`           | CPU cores |
| `ESCARP_PASSWORD_HASHING_QUEUE_LIMIT`           | `32`      |
| `ESCARP_PASSWORD_HASHING_MAX_WAIT_SECONDS`      | `5`       |

Unverified accounts reserve their username for
`ESCARP_REGISTRATION_RESERVATION_HOURS`; afterwards a new registration may
claim it. Expired registrations are deleted every
`ESCARP_REGISTRATION_CLEANUP_INTERVAL_SECONDS`. An email address becomes unique
once it is verified. Registrations beyond the password hashing capacity and
queue limit are rejected with `503 service_busy`.

### Email verification and delivery

| Variable                                           | Default                        |
| -------------------------------------------------- | ------------------------------ |
| `ESCARP_PUBLIC_APP_URL`                            | `http://localhost:3000`        |
| `ESCARP_MAIL_TRANSPORT` (`none`, `file` or `smtp`) | `none`                         |
| `ESCARP_MAIL_FROM`                                 | required for `file` and `smtp` |
| `ESCARP_MAIL_FILE_DIRECTORY`                       | required for `file`            |
| `ESCARP_SMTP_URL`                                  | required for `smtp`            |
| `ESCARP_EMAIL_VERIFICATION_HASH_KEY`               | required for `file` and `smtp` |
| `ESCARP_EMAIL_VERIFICATION_RECIPIENT_LIMIT`        | `5`                            |
| `ESCARP_EMAIL_VERIFICATION_ACCOUNT_LIMIT`          | `3`                            |
| `ESCARP_EMAIL_VERIFICATION_LIMIT_WINDOW_SECONDS`   | `3600`                         |
| `ESCARP_EMAIL_VERIFICATION_RATE_LIMIT_REQUESTS`    | `10`                           |
| `ESCARP_EMAIL_VERIFICATION_RESEND_QUEUE_CAPACITY`  | `100`                          |

Verification emails link to `ESCARP_PUBLIC_APP_URL/verify-email#token=…`; the
page posts the token to `POST /api/v1/auth/email-verification/confirm` after the
user confirms. `POST /api/v1/auth/email-verification/resend` sends a new link.
Each recipient address and account receives at most the configured number of
verification emails per window, across all API instances; every delivery
attempt counts. Pending emails are stored in PostgreSQL, survive restarts and
are retried with increasing delays before delivery is abandoned; a resend
request queues a new one. The per-client rate limits and the queue of resend
lookups are held in memory per instance; a full queue is answered with
`503 service_busy`.

Delivery records identify recipients by an HMAC-SHA-256 of the address, keyed
with `ESCARP_EMAIL_VERIFICATION_HASH_KEY` (at least 32 bytes, hex-encoded, for
example from `openssl rand -hex 32`). All instances must use the same key.
Changing the key restarts the per-recipient limits for one limit window; the
per-account limits are unaffected. Keep the key outside the database and its
backups.

With `ESCARP_MAIL_TRANSPORT=file`, emails are written to
`ESCARP_MAIL_FILE_DIRECTORY` for local development instead of being sent.
`ESCARP_SMTP_URL` takes the form `smtps://user:password@host:465` or
`smtp://user:password@host:587?tls=required`.

### Sessions and sign-in

| Variable                                       | Default             |
| ---------------------------------------------- | ------------------- |
| `ESCARP_SESSION_IDLE_TIMEOUT_SECONDS`          | `604800` (7 days)   |
| `ESCARP_SESSION_LIFETIME_SECONDS`              | `2592000` (30 days) |
| `ESCARP_SESSION_MAX_PER_USER`                  | `100`               |
| `ESCARP_SESSION_COOKIE_SECURE`                 | `true`              |
| `ESCARP_SESSION_CLEANUP_INTERVAL_SECONDS`      | `600`               |
| `ESCARP_LOGIN_RATE_LIMIT_REQUESTS`             | `20`                |
| `ESCARP_LOGIN_RATE_LIMIT_WINDOW_SECONDS`       | `300`               |
| `ESCARP_LOGIN_IDENTIFIER_LIMIT`                | `10`                |
| `ESCARP_LOGIN_IDENTIFIER_LIMIT_WINDOW_SECONDS` | `900`               |

Logging in with a username or verified email address starts a server-side
session. Only the SHA-256 hash of the session token is stored; the token itself
is sent in the HttpOnly cookie `__Host-escarp_session`. A session expires after
`ESCARP_SESSION_IDLE_TIMEOUT_SECONDS` without activity and at the latest after
`ESCARP_SESSION_LIFETIME_SECONDS`. Logging in beyond
`ESCARP_SESSION_MAX_PER_USER` revokes the least recently used sessions.
State-changing requests authenticated by the cookie must send the session's
CSRF token in the `X-CSRF-Token` header. Login attempts are limited per client
and per identifier; both limits are held in memory per instance.

Browsers may only log in from the origin of `ESCARP_PUBLIC_APP_URL`, so set it
to the address of the web application, including the development server's
port. The expected origin comes from this setting alone, never from `Host` or
forwarded headers. `ESCARP_SESSION_COOKIE_SECURE=false` is only accepted when
`ESCARP_PUBLIC_APP_URL` is an `http` URL on `localhost`, `*.localhost` or a
loopback, private or link-local address, for development where browsers reject secure cookies;
the cookie is then named `escarp_session`. Behind a TLS-terminating reverse
proxy, keep the default: the `Secure` attribute does not depend on how the
proxy reaches the API.

### Articles

| Variable                                       | Default                |
| ---------------------------------------------- | ---------------------- |
| `ESCARP_ARTICLE_CREATION_LIMIT`                | `20`                   |
| `ESCARP_ARTICLE_PUBLISH_LIMIT`                 | `120`                  |
| `ESCARP_ARTICLE_LIMIT_WINDOW_SECONDS`          | `3600`                 |
| `ESCARP_ARTICLE_SNAPSHOT_QUOTA_BYTES`          | `268435456` (256 MiB)  |
| `ESCARP_ARTICLE_SNAPSHOT_QUOTA_WINDOW_SECONDS` | `86400` (24 hours)     |
| `ESCARP_ARTICLE_DOCUMENT_WRITE_CONCURRENCY`    | `2`                    |

Each account may create `ESCARP_ARTICLE_CREATION_LIMIT` articles and publish
`ESCARP_ARTICLE_PUBLISH_LIMIT` revisions, including new articles, within
`ESCARP_ARTICLE_LIMIT_WINDOW_SECONDS`. The stored size of its revisions within
`ESCARP_ARTICLE_SNAPSHOT_QUOTA_WINDOW_SECONDS` may not exceed
`ESCARP_ARTICLE_SNAPSHOT_QUOTA_BYTES`. These limits are counted in the database,
so they apply across all instances. Each instance reads at most
`ESCARP_ARTICLE_DOCUMENT_WRITE_CONCURRENCY` article documents at a time and
answers further writes with `503 service_busy`; a large document can take
around 110 MiB of memory while it is processed.

### Roles and permissions

Permissions are defined by the server and granted through roles; an account or
bot can hold several roles. Nobody can grant a permission they do not hold, and
roles and role assignments can only be changed where they affect accounts whose
permissions do not exceed the caller's. Changes to roles are recorded in an
audit log that the API cannot alter. See
[First administrator](#first-administrator) for granting the first
administrator.

## Contributing

Contributions are welcome. [CONTRIBUTING.md](CONTRIBUTING.md) describes the
development setup, code style, checks and how changes are reviewed. Questions
and ideas belong in
[Discussions](https://github.com/escarphq/escarp/discussions).

## Security

Please report vulnerabilities privately as described in
[SECURITY.md](SECURITY.md), never in public issues.

## License

Escarp is licensed under the
[GNU Affero General Public License v3.0 only](LICENSE). Encyclopedia content
is intended to be published under CC BY-SA 4.0. Media and other third-party
assets keep their own licenses; the bundled fonts are licensed under the SIL
Open Font License, stored next to them.
