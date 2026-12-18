# Escarp

Escarp is an independent, open-source encyclopedia built around accessibility,
creative freedom, transparency and the preservation of knowledge. Every
documentable subject deserves a place, without artificial notability
requirements.

## Status

Escarp is in early development. No encyclopedia features are available yet.

Implemented:

- API service with configuration, structured logging and health endpoints
- PostgreSQL connection with migrations applied at startup
- Persistence for identities, user accounts, profiles and email addresses
- Registration with Argon2id password hashing, email verification and
  automatic cleanup of expired registrations (no login yet)
- Web application foundation with shared design tokens
- Docker Compose development environment and CI

Planned:

- Articles with transparent revision history
- Visual article editor with collaborative editing
- Public, documented REST API for third-party developers
- Self-hosting support

## Repository

| Path           | Purpose                                   |
| -------------- | ----------------------------------------- |
| `escarp_api/`  | HTTP API (Rust, Axum, SQLx)               |
| `escarp_app/`  | Web application (SvelteKit, TypeScript)   |
| `migrations/`  | PostgreSQL migrations, applied at startup |
| `escarp_docs/` | API documentation (OpenAPI)               |

## Requirements

- Rust (version pinned in `rust-toolchain.toml`)
- Node.js 22.17 or newer
- pnpm 9.7 or newer (switches to the version pinned in `package.json`)
- Docker with Docker Compose

## Development

Start the full stack in containers:

```sh
docker compose up --build
```

Caddy serves the web application on `http://localhost:3000` and forwards
requests under `/api/` to the API, which is not exposed directly. Ports can be
changed through `ESCARP_APP_PORT` and `ESCARP_POSTGRES_PORT`.

To run the API and the web application natively, start only the database:

```sh
cp .env.example .env
docker compose up -d postgres
cargo run --package escarp_api
pnpm install
pnpm dev
```

The development server forwards `/api` requests to `http://localhost:8080`;
set `ESCARP_API_URL` to use a different API address. Logins are only accepted
from the origin of `ESCARP_PUBLIC_APP_URL`, which verification emails also
link to, so set it to `http://localhost:5173` when you use the development
server.

## Configuration

The API is configured through environment variables:

| Variable                                           | Default                        |
| -------------------------------------------------- | ------------------------------ |
| `DATABASE_URL`                                     | required                       |
| `ESCARP_API_BIND_ADDRESS`                          | `127.0.0.1:8080`               |
| `ESCARP_LOG_FORMAT` (`text` or `json`)             | `text`                         |
| `ESCARP_DATABASE_MAX_CONNECTIONS`                  | `10`                           |
| `ESCARP_DATABASE_ACQUIRE_TIMEOUT_SECONDS`          | `5`                            |
| `ESCARP_DATABASE_RUN_MIGRATIONS`                   | `true`                         |
| `ESCARP_TRUSTED_PROXIES`                           | none                           |
| `ESCARP_REGISTRATION_RESERVATION_HOURS`            | `24`                           |
| `ESCARP_REGISTRATION_RATE_LIMIT_REQUESTS`          | `10`                           |
| `ESCARP_REGISTRATION_RATE_LIMIT_WINDOW_SECONDS`    | `3600`                         |
| `ESCARP_PASSWORD_HASHING_CONCURRENCY`              | CPU cores                      |
| `ESCARP_PASSWORD_HASHING_QUEUE_LIMIT`              | `32`                           |
| `ESCARP_PASSWORD_HASHING_MAX_WAIT_SECONDS`         | `5`                            |
| `ESCARP_REGISTRATION_CLEANUP_INTERVAL_SECONDS`     | `300`                          |
| `ESCARP_PUBLIC_APP_URL`                            | `http://localhost:3000`        |
| `ESCARP_EMAIL_VERIFICATION_RECIPIENT_LIMIT`        | `5`                            |
| `ESCARP_EMAIL_VERIFICATION_ACCOUNT_LIMIT`          | `3`                            |
| `ESCARP_EMAIL_VERIFICATION_LIMIT_WINDOW_SECONDS`   | `3600`                         |
| `ESCARP_EMAIL_VERIFICATION_RATE_LIMIT_REQUESTS`    | `10`                           |
| `ESCARP_MAIL_TRANSPORT` (`none`, `file` or `smtp`) | `none`                         |
| `ESCARP_MAIL_FROM`                                 | required for `file` and `smtp` |
| `ESCARP_MAIL_FILE_DIRECTORY`                       | required for `file`            |
| `ESCARP_SMTP_URL`                                  | required for `smtp`            |
| `ESCARP_EMAIL_VERIFICATION_HASH_KEY`               | required for `file` and `smtp` |
| `ESCARP_EMAIL_VERIFICATION_RESEND_QUEUE_CAPACITY`  | `100`                          |
| `ESCARP_SESSION_IDLE_TIMEOUT_SECONDS`              | `604800` (7 days)              |
| `ESCARP_SESSION_LIFETIME_SECONDS`                  | `2592000` (30 days)            |
| `ESCARP_SESSION_MAX_PER_USER`                      | `100`                          |
| `ESCARP_SESSION_COOKIE_SECURE`                     | `true`                         |
| `ESCARP_SESSION_CLEANUP_INTERVAL_SECONDS`          | `600`                          |
| `ESCARP_LOGIN_RATE_LIMIT_REQUESTS`                 | `20`                           |
| `ESCARP_LOGIN_RATE_LIMIT_WINDOW_SECONDS`           | `300`                          |
| `ESCARP_LOGIN_IDENTIFIER_LIMIT`                    | `10`                           |
| `ESCARP_LOGIN_IDENTIFIER_LIMIT_WINDOW_SECONDS`     | `900`                          |
| `ESCARP_ARTICLE_CREATION_LIMIT`                    | `20`                           |
| `ESCARP_ARTICLE_PUBLISH_LIMIT`                     | `120`                          |
| `ESCARP_ARTICLE_LIMIT_WINDOW_SECONDS`              | `3600`                         |
| `ESCARP_ARTICLE_SNAPSHOT_QUOTA_BYTES`              | `268435456` (256 MiB)          |
| `ESCARP_ARTICLE_SNAPSHOT_QUOTA_WINDOW_SECONDS`     | `86400` (24 hours)             |
| `ESCARP_ARTICLE_DOCUMENT_WRITE_CONCURRENCY`        | `2`                            |
| `RUST_LOG`                                         | `info`                         |

`ESCARP_TRUSTED_PROXIES` is a comma-separated list of IP addresses or networks
of reverse proxies. `X-Forwarded-For` is only evaluated for requests from these
addresses. Unverified accounts reserve their username for
`ESCARP_REGISTRATION_RESERVATION_HOURS`; afterwards a new registration may
claim it. Expired registrations are deleted every
`ESCARP_REGISTRATION_CLEANUP_INTERVAL_SECONDS`. An email address becomes unique
once it is verified. Registrations beyond the password hashing capacity and
queue limit are rejected with `503 service_busy`.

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

Logging in with a username or verified email address starts a server-side
session. Only the SHA-256 hash of the session token is stored; the token itself
is sent in the HttpOnly cookie `__Host-escarp_session`. A session expires after
`ESCARP_SESSION_IDLE_TIMEOUT_SECONDS` without activity and at the latest after
`ESCARP_SESSION_LIFETIME_SECONDS`. Logging in beyond
`ESCARP_SESSION_MAX_PER_USER` revokes the least recently used sessions.
State-changing requests authenticated by the cookie must send the session's
CSRF token in the `X-CSRF-Token` header. Login attempts are limited per client
and per identifier; both limits are held in memory per instance. Browsers may
only log in from the origin of `ESCARP_PUBLIC_APP_URL`, so set it to the address
of the web application, including the development server's port. The expected
origin comes from this setting alone, never from `Host` or forwarded headers.
`ESCARP_SESSION_COOKIE_SECURE=false` is only accepted when
`ESCARP_PUBLIC_APP_URL` is an `http` URL on `localhost` or a loopback, private
or link-local address, for development where browsers reject secure cookies;
the cookie is then named `escarp_session`. Behind a TLS-terminating reverse
proxy, keep the default: the `Secure` attribute does not depend on how the
proxy reaches the API.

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

Each account may create `ESCARP_ARTICLE_CREATION_LIMIT` articles and publish
`ESCARP_ARTICLE_PUBLISH_LIMIT` revisions, including new articles, within
`ESCARP_ARTICLE_LIMIT_WINDOW_SECONDS`. The stored size of its revisions within
`ESCARP_ARTICLE_SNAPSHOT_QUOTA_WINDOW_SECONDS` may not exceed
`ESCARP_ARTICLE_SNAPSHOT_QUOTA_BYTES`. These limits are counted in the database,
so they apply across all instances. Each instance reads at most
`ESCARP_ARTICLE_DOCUMENT_WRITE_CONCURRENCY` article documents at a time and
answers further writes with `503 service_busy`; a large document can take
around 110 MiB of memory while it is processed.

Permissions are defined by the server and granted through roles; an account or
bot can hold several roles. Nobody can grant a permission they do not hold, and
roles and role assignments can only be changed where they affect accounts whose
permissions do not exceed the caller's. Changes to roles are recorded in an
audit log that the API cannot alter. To grant the first administrator, register and verify an account,
then run the following on the server:

```sh
escarp_api grant-administrator <username>
```

With Docker Compose, run
`docker compose exec api escarp_api grant-administrator <username>`. The
command assigns the `Administrator` role, which holds every permission, and
also restores that role's permissions after an upgrade adds new ones. It
refuses to complete an existing `Administrator` role that lacks permissions
while other accounts hold it.

The endpoints are documented in [`escarp_docs/openapi.yaml`](escarp_docs/openapi.yaml).

Health endpoints:

- `GET /health/live` reports whether the process is running.
- `GET /health/ready` reports whether the database is reachable.

## Checks

```sh
cargo fmt --all --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
pnpm check
pnpm lint
pnpm build
```

The Rust tests need a running PostgreSQL server and `DATABASE_URL`, for
example through `docker compose up -d postgres` and the values from
`.env.example`. Each database test runs in its own temporary database.

## License

Escarp is licensed under the [GNU Affero General Public License v3.0 only](LICENSE).
