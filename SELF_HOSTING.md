# Self-hosting Escarp

Escarp is designed to be self-hosted: a small installation runs on a single
server and does not depend on services operated by the Escarp project. This
guide describes how to run the current stack and how the API is configured.

> [!WARNING]
> Escarp is in early development and not ready for production use. There are
> no releases and no published container images, and the web application does
> not show articles from the API yet. The included Docker Compose setup is a
> development stack. Expect breaking changes until the first release.

## Development stack and production

The repository ships one Docker Compose setup, meant for running Escarp on
your own machine:

- PostgreSQL, the API, the web application and Caddy run as containers.
- All ports are bound to `127.0.0.1`, and Caddy serves plain HTTP.
- PostgreSQL uses the default credentials `escarp`/`escarp`.
- Email is disabled, so new accounts cannot be verified.

There is no production configuration yet. A deployment that others can reach
has to be adapted by hand and needs at least:

- TLS at the reverse proxy and an `https` address in `ESCARP_PUBLIC_APP_URL`
  and in the web application's `ORIGIN`.
- A strong database password and regular database backups.
- An SMTP server for verification emails and a secret
  `ESCARP_EMAIL_VERIFICATION_HASH_KEY`.
- `ESCARP_TRUSTED_PROXIES` limited to the actual reverse proxy.
- A single API instance. Rate limits and the queue of verification email
  requests are held in memory per instance, so several instances weaken them.

## Requirements

- Docker with Docker Compose.
- An SMTP server, unless you only test locally.

Building and running Escarp without containers is described in
[CONTRIBUTING.md](CONTRIBUTING.md#development-setup).

## Running with Docker Compose

```sh
docker compose up --build
```

Caddy serves the web application on `http://localhost:3000` and forwards
requests under `/api/` to the API, which is not exposed directly. The API
applies database migrations at startup.

The containers run a production build of the web application, so the homepage
shows no sample articles. They also send no email, so new accounts cannot be
verified until a mail transport is configured, see
[Email and SMTP](#email-and-smtp). To try the full sign-up flow locally, use
the native setup in [CONTRIBUTING.md](CONTRIBUTING.md#development-setup), which
writes emails to a directory.

The Compose file reads these variables from the environment or a `.env` file
next to it:

| Variable               | Default  | Purpose                                 |
| ---------------------- | -------- | --------------------------------------- |
| `ESCARP_APP_PORT`      | `3000`   | Port of the web application on the host |
| `ESCARP_POSTGRES_PORT` | `5432`   | Port of PostgreSQL on the host          |
| `POSTGRES_USER`        | `escarp` | Database user                           |
| `POSTGRES_PASSWORD`    | `escarp` | Database password                       |
| `POSTGRES_DB`          | `escarp` | Database name                           |
| `RUST_LOG`             | `info`   | Log filter of the API                   |

Other API settings can be added to the `api` service, for example in a
`compose.override.yaml`, which Docker Compose merges automatically. Keep files
that contain credentials out of version control.

## Reverse proxy

The web application and the API must share one origin. In the Compose stack,
Caddy routes `/api/*` to the API and everything else to the web application:

```caddyfile
:80 {
	handle /api/* {
		reverse_proxy api:8080
	}

	handle {
		reverse_proxy app:3000
	}
}
```

Any reverse proxy works if it keeps this split and passes the `Origin` header
through unchanged. Set `ESCARP_PUBLIC_APP_URL` on the API and `ORIGIN` on the
web application to the public address of that origin.

`ESCARP_TRUSTED_PROXIES` is a comma-separated list of IP addresses or networks
of reverse proxies. `X-Forwarded-For` is only evaluated for requests from these
addresses; the Compose stack trusts all private IPv4 ranges (`10.0.0.0/8`,
`172.16.0.0/12` and `192.168.0.0/16`). Rate limits group IPv6 clients by their `/64` network.

## Configuration

The API is configured through environment variables. It also reads a `.env`
file from its working directory or one of its parent directories.

### Public address

| Variable                | Default                 |
| ----------------------- | ----------------------- |
| `ESCARP_PUBLIC_APP_URL` | `http://localhost:3000` |

The public address of the web application. Verification emails link to it,
and browsers may only log in from its origin, so it must include the port if
the address has one. The expected origin comes from this setting alone, never
from `Host` or forwarded headers.

### Server and logging

| Variable                               | Default          |
| -------------------------------------- | ---------------- |
| `ESCARP_API_BIND_ADDRESS`              | `127.0.0.1:8080` |
| `ESCARP_LOG_FORMAT` (`text` or `json`) | `text`           |
| `ESCARP_TRUSTED_PROXIES`               | none             |
| `RUST_LOG`                             | `info`           |

The API container image binds to `0.0.0.0:8080` and logs JSON by default; the
Compose stack switches the log format to `text`.

### Database

| Variable                                  | Default  |
| ----------------------------------------- | -------- |
| `DATABASE_URL`                            | required |
| `ESCARP_DATABASE_MAX_CONNECTIONS`         | `10`     |
| `ESCARP_DATABASE_ACQUIRE_TIMEOUT_SECONDS` | `5`      |
| `ESCARP_DATABASE_RUN_MIGRATIONS`          | `true`   |

`DATABASE_URL` takes the form `postgres://user:password@host:5432/database`.
The Compose stack uses PostgreSQL 18 and stores its data in the
`postgres-data` volume.

### Registration and password hashing

| Variable                                       | Default   |
| ---------------------------------------------- | --------- |
| `ESCARP_REGISTRATION_RESERVATION_HOURS`        | `24`      |
| `ESCARP_REGISTRATION_CLEANUP_INTERVAL_SECONDS` | `300`     |
| `ESCARP_PASSWORD_HASHING_CONCURRENCY`          | CPU cores |
| `ESCARP_PASSWORD_HASHING_QUEUE_LIMIT`          | `32`      |
| `ESCARP_PASSWORD_HASHING_MAX_WAIT_SECONDS`     | `5`       |

Unverified accounts reserve their username for
`ESCARP_REGISTRATION_RESERVATION_HOURS`; afterwards a new registration may
claim it. Expired registrations are deleted every
`ESCARP_REGISTRATION_CLEANUP_INTERVAL_SECONDS`. An email address becomes unique
once it is verified. Registrations and logins beyond the password hashing
capacity and queue limit are rejected with `503 service_busy`.

### Email and SMTP

| Variable                                           | Default                        |
| -------------------------------------------------- | ------------------------------ |
| `ESCARP_MAIL_TRANSPORT` (`none`, `file` or `smtp`) | `none`                         |
| `ESCARP_MAIL_FROM`                                 | required for `file` and `smtp` |
| `ESCARP_MAIL_FILE_DIRECTORY`                       | required for `file`            |
| `ESCARP_SMTP_URL`                                  | required for `smtp`            |
| `ESCARP_EMAIL_VERIFICATION_HASH_KEY`               | required for `file` and `smtp` |
| `ESCARP_EMAIL_VERIFICATION_RECIPIENT_LIMIT`        | `5`                            |
| `ESCARP_EMAIL_VERIFICATION_ACCOUNT_LIMIT`          | `3`                            |
| `ESCARP_EMAIL_VERIFICATION_LIMIT_WINDOW_SECONDS`   | `3600`                         |
| `ESCARP_EMAIL_VERIFICATION_RESEND_QUEUE_CAPACITY`  | `100`                          |

`ESCARP_SMTP_URL` takes the form `smtps://user:password@host:465` or
`smtp://user:password@host:587?tls=required`. With `ESCARP_MAIL_TRANSPORT=file`,
emails are written to `ESCARP_MAIL_FILE_DIRECTORY` instead of being sent, which
is meant for local development.

Verification emails link to `ESCARP_PUBLIC_APP_URL/verify-email#token=…`; the
page posts the token to `POST /api/v1/auth/email-verification/confirm` after the
user confirms. `POST /api/v1/auth/email-verification/resend` sends a new link.
Each recipient address and account receives at most the configured number of
verification emails per window, across all API instances; every delivery
attempt counts. Pending emails are stored in PostgreSQL, survive restarts and
are retried with increasing delays before delivery is abandoned; a resend
request queues a new one. The queue of resend lookups is held in memory per
instance; a full queue is answered with `503 service_busy`.

Delivery records identify recipients by an HMAC-SHA-256 of the address, keyed
with `ESCARP_EMAIL_VERIFICATION_HASH_KEY` (at least 32 bytes, hex-encoded, for
example from `openssl rand -hex 32`). All instances must use the same key.
Changing the key starts the per-recipient limits afresh; the per-account
limits are unaffected. Keep the key outside the database and its
backups.

### Sessions and cookies

| Variable                                  | Default             |
| ----------------------------------------- | ------------------- |
| `ESCARP_SESSION_IDLE_TIMEOUT_SECONDS`     | `604800` (7 days)   |
| `ESCARP_SESSION_LIFETIME_SECONDS`         | `2592000` (30 days) |
| `ESCARP_SESSION_MAX_PER_USER`             | `100`               |
| `ESCARP_SESSION_COOKIE_SECURE`            | `true`              |
| `ESCARP_SESSION_CLEANUP_INTERVAL_SECONDS` | `600`               |

Logging in with a username or verified email address starts a server-side
session. Only the SHA-256 hash of the session token is stored; the token itself
is sent in the HttpOnly cookie `__Host-escarp_session`. A session expires after
`ESCARP_SESSION_IDLE_TIMEOUT_SECONDS` without activity and at the latest after
`ESCARP_SESSION_LIFETIME_SECONDS`. Logging in beyond
`ESCARP_SESSION_MAX_PER_USER` revokes the least recently used sessions.
State-changing requests authenticated by the cookie must send the session's
CSRF token in the `X-CSRF-Token` header.

`ESCARP_SESSION_COOKIE_SECURE=false` is only accepted when
`ESCARP_PUBLIC_APP_URL` is an `http` URL on `localhost`, `*.localhost` or a
loopback, private or link-local address, for development where browsers reject
secure cookies; the cookie is then named `escarp_session`. Behind a
TLS-terminating reverse proxy, keep the default: the `Secure` attribute does
not depend on how the proxy reaches the API.

### Rate limits

| Variable                                        | Default |
| ----------------------------------------------- | ------- |
| `ESCARP_REGISTRATION_RATE_LIMIT_REQUESTS`       | `10`    |
| `ESCARP_REGISTRATION_RATE_LIMIT_WINDOW_SECONDS` | `3600`  |
| `ESCARP_EMAIL_VERIFICATION_RATE_LIMIT_REQUESTS` | `10`    |
| `ESCARP_LOGIN_RATE_LIMIT_REQUESTS`              | `20`    |
| `ESCARP_LOGIN_RATE_LIMIT_WINDOW_SECONDS`        | `300`   |
| `ESCARP_LOGIN_IDENTIFIER_LIMIT`                 | `10`    |
| `ESCARP_LOGIN_IDENTIFIER_LIMIT_WINDOW_SECONDS`  | `900`   |

Registrations, email verification requests (confirmations and requests for a
new link) and login attempts are limited per client address; email
verification requests use `ESCARP_EMAIL_VERIFICATION_LIMIT_WINDOW_SECONDS` as
their window. Login
attempts are also limited per identifier. Password changes are limited to 5
per account in 15 minutes, and profile and badge changes to 30 per account in
10 minutes. All of these limits are held in memory per instance.

### Articles

| Variable                                       | Default               |
| ---------------------------------------------- | --------------------- |
| `ESCARP_ARTICLE_CREATION_LIMIT`                | `20`                  |
| `ESCARP_ARTICLE_PUBLISH_LIMIT`                 | `120`                 |
| `ESCARP_ARTICLE_LIMIT_WINDOW_SECONDS`          | `3600`                |
| `ESCARP_ARTICLE_SNAPSHOT_QUOTA_BYTES`          | `268435456` (256 MiB) |
| `ESCARP_ARTICLE_SNAPSHOT_QUOTA_WINDOW_SECONDS` | `86400` (24 hours)    |
| `ESCARP_ARTICLE_DOCUMENT_WRITE_CONCURRENCY`    | `2`                   |

Each account may create `ESCARP_ARTICLE_CREATION_LIMIT` articles and publish
`ESCARP_ARTICLE_PUBLISH_LIMIT` revisions, including new articles, within
`ESCARP_ARTICLE_LIMIT_WINDOW_SECONDS`. The stored size of its revisions within
`ESCARP_ARTICLE_SNAPSHOT_QUOTA_WINDOW_SECONDS` may not exceed
`ESCARP_ARTICLE_SNAPSHOT_QUOTA_BYTES`. These limits are counted in the database,
so they apply across all instances. Each instance reads at most
`ESCARP_ARTICLE_DOCUMENT_WRITE_CONCURRENCY` article documents at a time and
answers further writes with `503 service_busy`; a large document can take
around 110 MiB of memory while it is processed.

## First administrator

Permissions are defined by the server and granted through roles; an account or
bot can hold several roles. Nobody can grant a permission they do not hold, and
roles and role assignments can only be changed where they affect accounts whose
permissions do not exceed the caller's. Changes to roles are recorded in an
audit log that the API cannot alter.

To grant the first administrator, register and verify an account, which
requires a configured mail transport, then run the following on the server:

```sh
escarp_api grant-administrator <username>
```

With Docker Compose, run
`docker compose exec api escarp_api grant-administrator <username>`. The
command assigns the `Administrator` role, which holds every permission, and
also adds permissions to that role when an upgrade introduces new ones. It
refuses to complete an existing `Administrator` role that lacks permissions
while other accounts hold it. Access to the server is the root of trust; there
is no HTTP endpoint for creating the first administrator.

## Health checks

- `GET /health/live` reports whether the process is running.
- `GET /health/ready` reports whether the database is reachable.

Both are served by the API outside `/api/`, so the Caddy configuration of the
Compose stack does not forward them.

## Security notes

- Keep `.env` files, `ESCARP_SMTP_URL`, database credentials and
  `ESCARP_EMAIL_VERIFICATION_HASH_KEY` out of version control and logs.
- Keep `ESCARP_SESSION_COOKIE_SECURE` at its default whenever Escarp is served
  over HTTPS.
- List only your own reverse proxies in `ESCARP_TRUSTED_PROXIES`; otherwise
  clients can choose the address that rate limits see.
- Report vulnerabilities privately as described in [SECURITY.md](SECURITY.md).

The endpoints of the API are documented in
[`escarp_docs/openapi.yaml`](escarp_docs/openapi.yaml).
