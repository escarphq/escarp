# Self-hosting Rhemon

Rhemon is designed to be self-hosted: a small installation runs on a single
server and does not depend on services operated by the Rhemon project. This
guide describes how to run the current stack and how the API is configured.

> [!WARNING]
> Rhemon is in early development and not ready for production use. There are
> no releases and no published container images. Expect breaking changes until
> the first release.

## Development stack and production

The repository ships a Docker Compose setup for running Rhemon on your own
machine, and additions for a public installation in `compose.production.yaml`.
By default:

- PostgreSQL, OpenSearch, the API, the web application and Caddy run as
  containers.
- All ports are bound to `127.0.0.1`, and Caddy serves plain HTTP by default.
- OpenSearch runs without authentication or TLS. It publishes no port and is
  only reachable from the API over an internal network; keep it that way.
- `.env.example` sets weak example passwords for the database administrator and
  the API's database role.
- Uploaded media is stored in a local Docker volume.
- Email is disabled, so new accounts cannot be verified.

A deployment that others can reach needs at least the following; see
[Running in production](#running-in-production):

- TLS at the reverse proxy and an `https` address in `RHEMON_PUBLIC_APP_URL`
  and in the web application's `ORIGIN`, see [HTTPS](#https).
- Strong database passwords and regular backups of the database and the
  media storage, see [Backup and restore](#backup-and-restore).
- An SMTP server for verification emails and a secret
  `RHEMON_EMAIL_VERIFICATION_HASH_KEY`.
- A contact for reports about unlawful content and a secret
  `RHEMON_REPORT_ENCRYPTION_KEY`, see [Reports](#reports).
- A redaction register outside the server, see
  [Redaction register](#redaction-register).
- `RHEMON_TRUSTED_PROXIES` limited to the actual reverse proxy.
- A single API instance. Rate limits and the queue of verification email
  requests are held in memory per instance, so several instances weaken them.

## Requirements

- Docker with Docker Compose; `compose.production.yaml` needs Compose 2.24 or
  later.
- An SMTP server, unless you only test locally.
- Disk space for uploaded media, or a bucket in S3-compatible object storage.
- Memory and disk space for OpenSearch and, on Linux, a kernel setting, see
  [Resources for OpenSearch](#resources-for-opensearch). Search is optional;
  Rhemon also runs without it.

Building and running Rhemon without containers is described in
[CONTRIBUTING.md](CONTRIBUTING.md#development-setup).

## Running with Docker Compose

This section is for a new installation. If you already run one, do not copy
`.env.example`; read [Upgrading](#upgrading) first.

```sh
cp .env.example .env
docker compose up --build
```

Caddy serves the web application on `http://localhost:3000` and forwards
requests under `/api/` to the API, which is not exposed directly. The API
applies database migrations at startup. PostgreSQL stores its data in the
`postgres-data` volume, the API stores uploaded media in the `media-data`
volume and OpenSearch keeps the search index in the `opensearch-data` volume;
all of them persist when the containers are recreated.

The containers send no email, so new accounts cannot be verified until a mail
transport is configured, see
[Email and SMTP](#email-and-smtp). To try the full sign-up flow locally, use
the native setup in [CONTRIBUTING.md](CONTRIBUTING.md#development-setup), which
writes emails to a directory.

The Compose file reads its settings from the environment or a `.env` file next
to it. `.env.example` contains the ones to look at first:

| Variable                   | `.env.example` | Purpose                                 |
| -------------------------- | -------------- | --------------------------------------- |
| `COMPOSE_PROJECT_NAME`     | `rhemon`       | Prefix of containers and volumes        |
| `POSTGRES_PASSWORD`        | `rhemon`       | Password of the database administrator  |
| `RHEMON_DATABASE_PASSWORD` | `rhemon_api`   | Password of the API's database role     |
| `RHEMON_APP_PORT`          | `3000`         | Port of the web application on the host |
| `RHEMON_STUDIO_ENABLED`    | `false`        | See [Studio](#studio)                   |

The first three are required: without one of them, every Compose command stops
before it creates or starts anything. The passwords are examples for your own
computer; replace them before others can reach the installation.

These have defaults and only need a line in `.env` if you want another value:

| Variable                 | Default      | Purpose                        |
| ------------------------ | ------------ | ------------------------------ |
| `POSTGRES_USER`          | `rhemon`     | Database administrator         |
| `POSTGRES_DB`            | `rhemon`     | Database name                  |
| `RHEMON_DATABASE_USER`   | `rhemon_api` | Database role of the API       |
| `RHEMON_POSTGRES_PORT`   | `5432`       | Port of PostgreSQL on the host |
| `RHEMON_OPENSEARCH_HEAP` | `512m`       | Java heap of OpenSearch        |
| `RUST_LOG`               | `info`       | Log filter of the API          |

The optional addresses of [legal pages](#legal-pages) and the settings for
[reports](#reports) are also read from `.env`.

Choose the project name and the database values before the first start. Docker
Compose finds the volumes of an installation by its project name, so a
different name starts with empty volumes. PostgreSQL only reads the database
values when it creates its volume, and then creates the API's database role,
see [Database](#database).

Other API settings can be added to the `environment` of the `api` service in a
`compose.override.yaml`, which Docker Compose merges automatically unless
`COMPOSE_FILE` is set. Keep files that contain credentials out of version
control.

## Running in production

`compose.production.yaml` adds what a public installation needs. Use it
together with the Compose file by adding this block to `.env`, filling in the
empty values and replacing the two example passwords:

```sh
COMPOSE_PATH_SEPARATOR=:
COMPOSE_FILE=compose.yaml:compose.production.yaml
RHEMON_SITE_ADDRESS=
RHEMON_IMAGE_TAG=
RHEMON_DATABASE_RUNTIME_PASSWORD=
RHEMON_SMTP_URL=
RHEMON_MAIL_FROM=
RHEMON_EMAIL_VERIFICATION_HASH_KEY=
RHEMON_REPORT_EMAIL=
RHEMON_REPORT_ENCRYPTION_KEY=
RHEMON_REDACTION_REGISTER_STORAGE=
```

Add the settings of the storage you choose for the
[redaction register](#redaction-register).

With both files, Docker Compose:

- requires `RHEMON_SITE_ADDRESS` and derives the site address of Caddy,
  `RHEMON_PUBLIC_APP_URL` and the web application's `ORIGIN` from it as
  `https://` addresses, so the stack cannot start without HTTPS and Caddy
  serves nothing over plain HTTP but redirects, see [HTTPS](#https);
- publishes ports 80 and 443 and keeps Caddy's certificates in the
  `caddy-data` volume;
- sends email over SMTP;
- applies database migrations in a one-shot `migrate` service with the role
  `RHEMON_DATABASE_USER` before the API starts, and connects the API with a
  separate runtime role that cannot change the schema, see
  [Database](#database);
- writes the API log as JSON, rotates container logs and restarts containers
  after a failure or a reboot;
- runs the images `rhemon-api` and `rhemon-app` with the tag
  `RHEMON_IMAGE_TAG` and never builds or pulls them.

These variables are required in addition to the ones in
[Running with Docker Compose](#running-with-docker-compose); without one of
them, every Compose command stops before it creates or starts anything:

| Variable                             | Purpose                                                  |
| ------------------------------------ | -------------------------------------------------------- |
| `RHEMON_SITE_ADDRESS`                | Domain of the installation, such as `rhemon.example.org` |
| `RHEMON_IMAGE_TAG`                   | Tag of the images to run                                 |
| `RHEMON_SMTP_URL`                    | SMTP server, see [Email and SMTP](#email-and-smtp)       |
| `RHEMON_MAIL_FROM`                   | Sender of emails                                         |
| `RHEMON_EMAIL_VERIFICATION_HASH_KEY` | Secret key, see [Email and SMTP](#email-and-smtp)        |
| `RHEMON_REPORT_ENCRYPTION_KEY`       | Secret key, see [Reports](#reports)                      |
| `RHEMON_DATABASE_RUNTIME_PASSWORD`   | Database password of the API, see [Database](#database)  |
| `RHEMON_REDACTION_REGISTER_STORAGE`  | See [Redaction register](#redaction-register)            |

- `RHEMON_MAIL_REPLY_TO` is optional. Compose passes it to the API; see
  [Email and SMTP](#email-and-smtp).
- `RHEMON_SMTP_URL` must enforce TLS, with `smtps://` or with
  `?tls=required`; a plain `smtp://` URL sends without encryption.
  URL-encode special characters in the user name and password.
- The sender's domain needs SPF, DKIM and DMARC records as required by your
  SMTP provider, otherwise verification emails are likely to be marked as spam.
- Set `RHEMON_EMAIL_VERIFICATION_HASH_KEY` once and keep it.
- Set `RHEMON_REPORT_EMAIL`, `RHEMON_REPORT_URL` or both. Compose cannot
  require one of two variables, so the API refuses to start without either,
  see [Reports](#reports).
- Use long random values of letters and digits only for `POSTGRES_PASSWORD`,
  `RHEMON_DATABASE_PASSWORD` and `RHEMON_DATABASE_RUNTIME_PASSWORD`. The last
  two are inserted into database URLs without encoding.
- `RHEMON_DATABASE_RUNTIME_USER` is `rhemon_runtime` by default. It must differ
  from `POSTGRES_USER` and `RHEMON_DATABASE_USER`.
- Caddy also keeps listening on port `RHEMON_APP_PORT` of `127.0.0.1`.

### Images

There are no published images yet. Build both from the same commit and tag
them with it:

```sh
tag=$(git rev-parse --short=12 HEAD)
docker build -f rhemon_api/Dockerfile -t rhemon-api:$tag .
docker build -f rhemon_app/Dockerfile -t rhemon-app:$tag .
```

To build on another machine, copy the images to the server:

```sh
docker save rhemon-api:$tag rhemon-app:$tag | gzip | ssh server 'gunzip | docker load'
```

Always run the API and the web application from the same commit. Check out
that commit on the server too, so that `compose.yaml` and the `Caddyfile`
match the images. Then set `RHEMON_IMAGE_TAG`. On the very first start of an
installation, prepare the storage of the
[redaction register](#redaction-register), apply the migrations and create the
register before starting the stack:

```sh
docker compose run --rm migrate
docker compose run --rm migrate rhemon_api init-redaction-register
```

Then start the stack with `docker compose up --detach`. The `migrate` service applies database
migrations before the API starts; back up first, see [Backup and restore](#backup-and-restore), because an older
API refuses to start on a database that a newer one has migrated.

### Server

- Open only the ports for SSH, 80 and 443, including UDP on 443 for HTTP/3.
  Docker bypasses firewalls such as ufw for published ports; the Compose files
  publish ports 80 and 443 and bind every other port to `127.0.0.1`.
- Set `vm.max_map_count`, see [Resources for OpenSearch](#resources-for-opensearch).
- Compose sets no memory limits, and API settings beyond the ones above, such
  as S3 media storage, are not passed to the container. Add them in an
  override file listed in `COMPOSE_FILE`, for example
  `COMPOSE_FILE=compose.yaml:compose.production.yaml:compose.override.yaml`.
- Create the `caddy-sites` directory before the first start, even if it stays
  empty; otherwise Docker creates it owned by root.
- Run a single API instance.

## Reverse proxy

The web application and the API must share one origin. In the Compose stack,
Caddy routes `/api/*` to the API and everything else to the web application,
as configured in the [`Caddyfile`](Caddyfile). It also limits the time for
reading request headers to 10 seconds and adds these headers to every response:

- `Strict-Transport-Security`, which browsers only apply over HTTPS.
- `X-Content-Type-Options`, `X-Frame-Options`, `Referrer-Policy`,
  `Cross-Origin-Opener-Policy` and `Permissions-Policy`.

Caddy ends a response after 360 seconds, and since version 2.11.6 also when the
client accepts no data for a minute. It compresses the export of account data
(`GET /api/v1/account/export`), which makes it more likely to finish in time. An
export that is cut off reaches the client as a failed download.

Any reverse proxy works if it keeps this split, sets the same headers and passes
the `Origin` header through unchanged. Set `RHEMON_PUBLIC_APP_URL` on the API
and `ORIGIN` on the web application to the public address of that origin.

`RHEMON_TRUSTED_PROXIES` is a comma-separated list of IP addresses or networks
of reverse proxies. `X-Forwarded-For` is only evaluated for requests from these
addresses; the Compose stack trusts all private IPv4 ranges (`10.0.0.0/8`,
`172.16.0.0/12` and `192.168.0.0/16`). Rate limits group IPv6 clients by their `/64` network.

The web application takes the client address from the last entry of
`X-Forwarded-For` (`ADDRESS_HEADER` and `XFF_DEPTH` in `compose.yaml`). Caddy
sets that header itself and discards one sent by the client, so the web
application must only be reachable through Caddy. If another proxy sits in
front of Caddy, every request appears to come from that proxy unless you list
the address its connections arrive from in `RHEMON_PROXY_TRUSTED_PROXIES` and
raise `XFF_DEPTH` by one. List only that exact address, such as
`10.89.0.1/32`, never whole private ranges: every address listed there can set
the client address Rhemon sees. That proxy must replace `X-Forwarded-For` with
the client address instead of appending to it.

A proxy in front of Caddy that terminates HTTPS itself can reach Caddy over
HTTPS with `RHEMON_PROXY_TLS=internal`: Caddy then takes the certificate for
the site address from its own authority instead of requesting one. The front
proxy must send the site address as server name and trust the root certificate
`/data/caddy/pki/authorities/local/root.crt` in the `caddy-data` volume, not the
certificate Caddy presents, because Caddy renews that one every few hours.

### HTTPS

Caddy serves plain HTTP on port 80 unless `RHEMON_SITE_ADDRESS` names a
domain. For a domain whose DNS points to the server, Caddy obtains and renews
certificates automatically and redirects HTTP to HTTPS. Ports 80 and 443 must
be reachable from the internet, also for issuing certificates. An IP address
or `localhost` gets a certificate from Caddy's own authority, which browsers do
not trust.

Caddy keeps its certificates in `/data`; store it in a volume, otherwise it
requests new certificates on every start. `compose.production.yaml` sets the
site address, publishes the ports, stores the data in the `caddy-data` volume
and derives `RHEMON_PUBLIC_APP_URL` and `ORIGIN`.

Caddy also loads every file matching `/etc/caddy/sites/*.caddy`, for additional
site blocks such as a redirect from `www`. `compose.production.yaml` mounts the
directory `caddy-sites` next to the Compose files there, for example with a
file `caddy-sites/www.caddy`:

```caddyfile
www.rhemon.example.org {
	import security_headers
	redir https://rhemon.example.org{uri} permanent
}
```

Caddy obtains a certificate for every address in these files, so their DNS
records must point to the server as well. Without such files, Caddy logs a
warning at startup that no file matches.

## Configuration

The API and the web application are configured through environment variables.
An API without a container also reads a `.env` file from its working directory
or one of its parent directories.

Only `DATABASE_URL` is always required by the API; the Compose files set it.
A public installation needs the variables in
[Running in production](#running-in-production) as well. Everything else has
the defaults listed here, and an invalid value of a
`RHEMON_` variable stops the start with an error that names it.

For the API, an empty value counts as unset. An empty `RHEMON_MEDIA_STORAGE`,
for example, means `local`, even if S3 settings are present. Only
`RHEMON_PUBLIC_APP_URL`, `RHEMON_DATABASE_RUNTIME_ROLE` and, with OpenSearch,
`RHEMON_OPENSEARCH_CA_CERTIFICATE_FILE` are rejected when they are empty.

The Compose stack passes only the variables that its files name from `.env` to
the containers; the sections below say where that matters. Add any other
setting to the `api` service in an override file, see
[Running with Docker Compose](#running-with-docker-compose).

### Database

| Variable                                  | Default  |
| ----------------------------------------- | -------- |
| `DATABASE_URL`                            | required |
| `RHEMON_DATABASE_MAX_CONNECTIONS`         | `10`     |
| `RHEMON_DATABASE_ACQUIRE_TIMEOUT_SECONDS` | `5`      |
| `RHEMON_DATABASE_RUN_MIGRATIONS`          | `true`   |
| `RHEMON_MIGRATION_DATABASE_URL`           | none     |
| `RHEMON_DATABASE_RUNTIME_ROLE`            | none     |

`DATABASE_URL` takes the form `postgres://user:password@host:5432/database`.
The Compose stack uses PostgreSQL 18 and stores its data in the
`postgres-data` volume.

The Compose stack connects the API with the role `RHEMON_DATABASE_USER`, not
with the administrator `POSTGRES_USER`. When PostgreSQL creates its volume,
`tools/postgres/create-api-role.sh` creates that role. The role owns the
database, its schema and its tables, so the API can apply migrations, but it is
not a superuser and cannot create roles or databases or read files on the
server. Backups and maintenance keep using `POSTGRES_USER`, which must be a
different role.

The same script sets the password again and makes the role the owner of every
table, view and function that another role created, for example after a
restore. Running it again is safe.
To change the password, set a new `RHEMON_DATABASE_PASSWORD` in `.env` and run:

```sh
docker compose up --detach --wait postgres
docker compose exec -T postgres sh /docker-entrypoint-initdb.d/20-create-api-role.sh
docker compose up --detach
```

Between the second and the last command, the API cannot open new database
connections, so run them together. A restore brings back the password the role
had when the backup was made; if it differs from `.env`, run the second command
again.

Keep PostgreSQL's `log_statement` setting at its default `none`; with `ddl` or
`all`, the server log would record the password the script sets.

#### Separate runtime role

A public installation separates the role that changes the schema from the role
the API runs with. `rhemon_api migrate` connects with
`RHEMON_MIGRATION_DATABASE_URL`, the role that owns the schema, applies all
migrations and then grants the role named in `RHEMON_DATABASE_RUNTIME_ROLE`
what the API needs: reading and writing the tables, but only reading the
migration history and only adding to the audit log. It grants these again on
every run, so running it again is safe. The API itself then connects with
`DATABASE_URL` as that runtime role.

Unless `RHEMON_PUBLIC_APP_URL` is an `http` address on `localhost` or a
loopback, private or link-local IP address:

- `migrate` needs `RHEMON_MIGRATION_DATABASE_URL`; only local development may
  leave it out and migrate with `DATABASE_URL`;
- the API, `grant-administrator` and `rebuild-search-index` refuse to start
  when `RHEMON_DATABASE_RUN_MIGRATIONS` is not `false`, when the role of
  `DATABASE_URL` is a superuser, owns the schema or its tables, or may create
  objects in it, or when the database lacks a migration of the running version.

With `compose.production.yaml`, `create-api-role.sh` also creates the runtime
role `RHEMON_DATABASE_RUNTIME_USER` with `RHEMON_DATABASE_RUNTIME_PASSWORD`. It
can log in and connect to the database, but holds no other rights until
`migrate` grants them. The one-shot `migrate` service runs before every start
of the API with the credentials of `RHEMON_DATABASE_USER`, which therefore never
reach the API container. The commands in this guide that run in the `api`
container, such as `grant-administrator`, use the runtime role. To change the
runtime role's password, proceed as above with a new
`RHEMON_DATABASE_RUNTIME_PASSWORD`.

### Network and HTTPS

| Variable                               | Default                 | Needed when                                |
| -------------------------------------- | ----------------------- | ------------------------------------------ |
| `RHEMON_PUBLIC_APP_URL`                | `http://localhost:3000` | the address differs; set by Compose        |
| `RHEMON_SITE_ADDRESS`                  | `:80`                   | required by `compose.production.yaml`      |
| `RHEMON_APP_PORT`                      | `3000`                  | the port is taken; Compose only            |
| `RHEMON_API_BIND_ADDRESS`              | `127.0.0.1:8080`        | the API runs without a container           |
| `RHEMON_TRUSTED_PROXIES`               | none                    | behind a reverse proxy; set by Compose     |
| `RHEMON_PROXY_TRUSTED_PROXIES`         | none                    | a proxy sits in front of Caddy             |
| `RHEMON_PROXY_TLS` (`internal`)        | `automatic`             | a proxy in front of Caddy terminates HTTPS |
| `RHEMON_LOG_FORMAT` (`text` or `json`) | `text`                  | you want another format than Compose sets  |
| `RUST_LOG`                             | `info`                  | you need more or fewer log messages        |

`RHEMON_PUBLIC_APP_URL` is the public address of the web application.
Verification emails link to it, and browsers may only log in from its origin,
so it must include the port if the address has one. The expected origin comes
from this setting alone, never from `Host` or forwarded headers. The web
application needs the same address in `ORIGIN`. See [Reverse proxy](#reverse-proxy) and [HTTPS](#https).

The API container image binds to `0.0.0.0:8080` and logs JSON by default; the
Compose stack switches the log format to `text`, and `compose.production.yaml`
switches it back to `json`.

### Email and SMTP

| Variable                                           | Default                                                      |
| -------------------------------------------------- | ------------------------------------------------------------ |
| `RHEMON_MAIL_TRANSPORT` (`none`, `file` or `smtp`) | `none`                                                       |
| `RHEMON_MAIL_FROM`                                 | `Rhemon <noreply@localhost>` for `file`, required for `smtp` |
| `RHEMON_MAIL_REPLY_TO`                             | none                                                         |
| `RHEMON_MAIL_FILE_DIRECTORY`                       | `mail-outbox`                                                |
| `RHEMON_SMTP_URL`                                  | required for `smtp`                                          |
| `RHEMON_EMAIL_VERIFICATION_HASH_KEY`               | required for `file` and `smtp`                               |
| `RHEMON_EMAIL_VERIFICATION_RECIPIENT_LIMIT`        | `5`                                                          |
| `RHEMON_EMAIL_VERIFICATION_ACCOUNT_LIMIT`          | `3`                                                          |
| `RHEMON_EMAIL_VERIFICATION_LIMIT_WINDOW_SECONDS`   | `3600`                                                       |
| `RHEMON_EMAIL_VERIFICATION_RESEND_QUEUE_CAPACITY`  | `100`                                                        |

`RHEMON_SMTP_URL` takes the form `smtps://user:password@host:465` or
`smtp://user:password@host:587?tls=required`. With `RHEMON_MAIL_TRANSPORT=file`,
emails are written to `RHEMON_MAIL_FILE_DIRECTORY` instead of being sent, which
is meant for local development.

`RHEMON_MAIL_FROM` is the sender of every email; today these are only account
emails: email verification and password reset. `RHEMON_MAIL_REPLY_TO` is
optional and sets the Reply-To address of every email, for example a mailbox
that is read. Both take an address with or without a display name, such as
`Rhemon <accounts@rhemon.example.org>`.

Verification emails link to `RHEMON_PUBLIC_APP_URL/verify-email#token=…`; the
page posts the token to `POST /api/v1/auth/email-verification/confirm` after the
user confirms. `POST /api/v1/auth/email-verification/resend` sends a new link.
Each recipient address and account receives at most the configured number of
verification emails per window, across all API instances; every delivery
attempt counts. Pending emails are stored in PostgreSQL, survive restarts and
are retried with increasing delays before delivery is abandoned; a resend
request queues a new one. The queue of resend lookups is held in memory per
instance; a full queue is answered with `503 service_busy`.

Delivery records identify recipients by an HMAC-SHA-256 of the address, keyed
with `RHEMON_EMAIL_VERIFICATION_HASH_KEY` (at least 32 bytes, hex-encoded, for
example from `openssl rand -hex 32`). All instances must use the same key.
Changing the key starts the per-recipient limits afresh; the per-account
limits are unaffected. Keep the key outside the database and its
backups.

### Media storage

| Variable                                 | Default             |
| ---------------------------------------- | ------------------- |
| `RHEMON_MEDIA_STORAGE` (`local` or `s3`) | `local`             |
| `RHEMON_MEDIA_LOCAL_DIRECTORY`           | `data/media`        |
| `RHEMON_MEDIA_S3_BUCKET`                 | required for `s3`   |
| `RHEMON_MEDIA_S3_REGION`                 | `us-east-1`         |
| `RHEMON_MEDIA_S3_ENDPOINT`               | none (Amazon S3)    |
| `RHEMON_MEDIA_S3_ACCESS_KEY_ID`          | required for `s3`   |
| `RHEMON_MEDIA_S3_SECRET_ACCESS_KEY`      | required for `s3`   |
| `RHEMON_MEDIA_S3_VIRTUAL_HOSTED_STYLE`   | `false`             |

Media files are stored outside the database. Uploads wait under `staging/`
until they are processed; afterwards the uploaded file and its variants are
kept under `blobs/`, named by their SHA-256 checksum and, for files stored since
the [media storage upgrade](#media-storage-upgrade), a unique suffix. Images
with identical files share them. The database records which files belong to
which image, so the media storage is only usable together with its database.
Every installation needs its own directory or bucket; two installations must
never share one, because they could delete each other's files. Rhemon has no
tool for moving media between storage backends; choose the backend before the
first upload.

**Local directory.** The API creates the directory if it is missing; a
relative path is resolved against the working directory of the API. The
container image sets it to `/var/lib/rhemon/media`, where the Compose stack
mounts the `media-data` volume. The API container runs as user ID `10001`,
which must be able to write to the directory: if you mount a host directory
instead of the volume, give that user ownership, for example with
`chown -R 10001:10001 /srv/rhemon/media`. A local directory can only be shared
by API instances that see the same file system.

**S3-compatible object storage.** Set `RHEMON_MEDIA_STORAGE=s3` and the
bucket's connection details, for example in a `compose.override.yaml`:

```yaml
services:
  api:
    environment:
      RHEMON_MEDIA_STORAGE: s3
      RHEMON_MEDIA_S3_ENDPOINT: https://s3.example.com
      RHEMON_MEDIA_S3_REGION: eu-central-1
      RHEMON_MEDIA_S3_BUCKET: rhemon-media
      RHEMON_MEDIA_S3_ACCESS_KEY_ID: ${RHEMON_MEDIA_S3_ACCESS_KEY_ID}
      RHEMON_MEDIA_S3_SECRET_ACCESS_KEY: ${RHEMON_MEDIA_S3_SECRET_ACCESS_KEY}
```

Docker Compose takes the two `${…}` values from the environment or the `.env`
file next to `compose.yaml`, which keeps the credentials out of the override
file.

- Create the bucket before starting the API; the API does not create it.
- Keep the bucket private. The API reads the files itself and delivers them
  under `/api/v1/media/`, so clients never access the bucket.
- The access key needs to read, write, delete and list objects in the bucket.
  Only static access keys are supported.
- With bucket versioning or object lock, the provider may keep the content of
  files that Rhemon has deleted.
- Without `RHEMON_MEDIA_S3_ENDPOINT`, the API uses Amazon S3 in
  `RHEMON_MEDIA_S3_REGION`. The endpoint must be an `http` or `https` URL;
  use `http` only for local tests.
- Requests use path-style addressing. Set
  `RHEMON_MEDIA_S3_VIRTUAL_HOSTED_STYLE=true` if your provider requires the
  bucket name in the host name.

### Search

| Variable                                           | Default                   |
| -------------------------------------------------- | ------------------------- |
| `RHEMON_SEARCH_PROVIDER` (`disabled`/`opensearch`) | `disabled`                |
| `RHEMON_OPENSEARCH_URL`                            | required for `opensearch` |
| `RHEMON_OPENSEARCH_USERNAME`                       | none                      |
| `RHEMON_OPENSEARCH_PASSWORD`                       | none                      |
| `RHEMON_OPENSEARCH_CA_CERTIFICATE_FILE`            | none                      |
| `RHEMON_OPENSEARCH_INDEX_PREFIX`                   | `rhemon`                  |

The article search uses OpenSearch. The Compose stack starts OpenSearch 3.10.1,
the only version Rhemon has been tested with, and sets the provider and URL for
it. Outside Compose, search is off until you configure it. The index only
contains published articles and is derived from PostgreSQL, which remains the
source of truth.

#### Resources for OpenSearch

These values were measured with 100,000 generated articles of 13 KiB each and
the default heap of 512 MiB. Your own articles will lead to other values.

| Measurement                                 | Value         |
| ------------------------------------------- | ------------- |
| Memory with an empty index                  | 1.0 GiB       |
| Memory after indexing                       | 1.3 GiB       |
| Highest memory, under search load           | 1.6 GiB       |
| Size of the index, right after it was built | 2.1 GB        |
| Size of the index, a few minutes later      | 1.3 GB        |
| Time to build the index                     | a few minutes |

The test ran on Docker Desktop for Windows with 28 CPUs and 15.5 GiB of memory,
not on a Linux server. Memory means the OpenSearch process without the file
system cache, which takes additional memory while it is free. With the container
limited to 1.5 GiB and 2 CPUs, indexing and searching the same articles also
completed.

`RHEMON_OPENSEARCH_HEAP` sets the minimum and maximum Java heap. OpenSearch
needs clearly more memory than its heap, and the Compose file sets no memory
limit for the container.

On Linux, OpenSearch asks for a `vm.max_map_count` of at least `262144`. Set it
on the host, not in the container. The bundled service runs as a single node,
for which OpenSearch skips its startup checks, so it does not report a value
that is too low. Check the current value:

```sh
cat /proc/sys/vm/max_map_count
```

If it is lower, set it permanently:

```sh
echo 'vm.max_map_count=262144' | sudo tee /etc/sysctl.d/99-opensearch.conf
sudo sysctl --system
```

#### External cluster

To use your own cluster, override the settings in a `compose.override.yaml`.
The profile keeps the bundled service from starting:

```yaml
services:
  opensearch:
    profiles: ["bundled-search"]
  api:
    environment:
      RHEMON_OPENSEARCH_URL: https://search.example.com:9200
      RHEMON_OPENSEARCH_USERNAME: ${RHEMON_OPENSEARCH_USERNAME}
      RHEMON_OPENSEARCH_PASSWORD: ${RHEMON_OPENSEARCH_PASSWORD}
      RHEMON_OPENSEARCH_CA_CERTIFICATE_FILE: /etc/rhemon/opensearch-ca.pem
    volumes:
      - ./opensearch-ca.pem:/etc/rhemon/opensearch-ca.pem:ro
```

- Use `https`. The API refuses to start if credentials are combined with an
  `http` URL, except for `localhost` and loopback addresses. Without
  credentials it accepts `http`; only use that on a private network, because
  anyone who reaches an unprotected OpenSearch can change or delete its data.
- Set the user name and password together and never as part of the URL.
- `RHEMON_OPENSEARCH_CA_CERTIFICATE_FILE` is only needed for a private
  certificate authority. It names a PEM file that user ID `10001` can read.
  Leave it and the volume out if the certificate is publicly trusted.
- Use a separate account that may create, delete, refresh, read and write
  indexes starting with `<prefix>-articles-` and manage their aliases.
- Every installation that shares a cluster needs its own
  `RHEMON_OPENSEARCH_INDEX_PREFIX`.
- The cluster must allow inline scripts, which the ranking uses.

To run the Compose stack without search, keep the `opensearch` entry above and
set only `RHEMON_SEARCH_PROVIDER: disabled` for the API.

#### Outages and rebuilding the index

If OpenSearch is down or restarts, only search is affected: it answers with
`503 search_unavailable`, while reading, writing and publishing continue.
`/health/ready` does not cover search. Changes wait in PostgreSQL and are
indexed once OpenSearch is back. Look for `updating the search index failed`
and `maintaining the search index failed` in the API log.

The API builds the index in the background and logs `search index is active`
when it is done. It also detects an index that is missing or does not match the
database, for example after a lost volume, and rebuilds it without intervention.
To request a rebuild yourself while the API is running:

```sh
docker compose exec api rhemon_api rebuild-search-index
```

An existing index keeps answering searches until the new one is complete, so
the disk needs room for both. Without an existing index, search stays
unavailable until then.

Before such a rebuild, keep at least 1.5 times the size of the current index
free on the OpenSearch disk, plus 10 % of the disk's total size. If the API
finds less, it keeps the current index, logs `a new search index is postponed`
and tries again later, after six hours at most. Plan for more if many articles
change during the rebuild: in a test with many changes and simulated crashes,
both indexes together briefly took more than three times the original size. The
old index is deleted about 10 minutes after the switch.

### Reports

| Variable                       | Default |
| ------------------------------ | ------- |
| `RHEMON_REPORT_EMAIL`          | none    |
| `RHEMON_REPORT_URL`            | none    |
| `RHEMON_REPORT_ENCRYPTION_KEY` | none    |

Anyone can report content that infringes their rights, violates someone's
privacy or is otherwise unlawful. `RHEMON_REPORT_EMAIL` and `RHEMON_REPORT_URL`
are the contact that the instance shows for such reports: an email address, a
page of the operator, or both. The URL must be an `https` address without
credentials or fragment. `GET /api/v1/reports/contact` returns the contact.

Reports sent through Rhemon itself (`POST /api/v1/reports`) are kept in a case
register in the database. The reported address, the description, the contact
address of the reporter and the notes made while handling a case form its case
file, which is encrypted with AES-256-GCM under `RHEMON_REPORT_ENCRYPTION_KEY`:
64 hexadecimal characters (32 bytes), for example from `openssl rand -hex 32`.
Without the key, the API accepts no reports itself, `form` is `false` in the
contact response, and it logs a warning. Holders of
the permission `reports.manage` handle cases and can delete the case file of a
case; its reference, category, status and processing steps remain and contain
no personal data.

Unless `RHEMON_PUBLIC_APP_URL` is an `http` address on `localhost` or a
loopback, private or link-local IP address, the API does not start without a
contact and a key, and accepts only an `https` contact URL.

Set the key once and keep it. Every case file stored so far can only be read
with it; if it is lost, they cannot be recovered. Keep a copy of the key outside
the server, apart from the database backups. Changing the key is not supported
yet.

### Redaction register

| Variable                                            | Default              |
| --------------------------------------------------- | -------------------- |
| `RHEMON_REDACTION_REGISTER_STORAGE` (`local`, `s3`) | none                 |
| `RHEMON_REDACTION_REGISTER_LOCAL_DIRECTORY`         | required for `local` |
| `RHEMON_REDACTION_REGISTER_S3_BUCKET`               | required for `s3`    |
| `RHEMON_REDACTION_REGISTER_S3_PREFIX`               | none                 |
| `RHEMON_REDACTION_REGISTER_S3_REGION`               | `us-east-1`          |
| `RHEMON_REDACTION_REGISTER_S3_ENDPOINT`             | none (Amazon S3)     |
| `RHEMON_REDACTION_REGISTER_S3_ACCESS_KEY_ID`        | required for `s3`    |
| `RHEMON_REDACTION_REGISTER_S3_SECRET_ACCESS_KEY`    | required for `s3`    |
| `RHEMON_REDACTION_REGISTER_S3_VIRTUAL_HOSTED_STYLE` | `false`              |
| `RHEMON_REDACTION_REGISTER_RETENTION_DAYS`          | `30`                 |

Unlawful or especially sensitive text and media can be removed from earlier
versions of an article. Each removal is also recorded in the redaction
register, a storage location outside the database. A database restored from a
backup may predate a removal; the register is there to apply it again. Entries
hold identifiers only, never the removed text or address.

The register also records every comment that its author deletes or a moderator
removes, and every removed comment that is shown again. These requests answer
503 if no register is configured; reading, writing and editing comments work
without one. Every deletion, removal and restoration adds a small entry that is
never deleted, so starting the API and the regular comparison take longer as the
register grows.

Unless `RHEMON_PUBLIC_APP_URL` is an `http` address on `localhost` or a
loopback, private or link-local IP address, the register is required. The API
refuses to start, without a way to override it, when:

- the register cannot be reached, or its local directory does not exist;
- the register was not created with `init-redaction-register`, or belongs to
  another installation;
- the register holds a removal the database does not know;
- the database holds a recent removal that is missing from the register;
- an entry cannot be read, or the register contains anything other than its own
  files; while the API runs, this is only logged;
- the last run of `reapply-redactions` did not complete;
- no register is configured but the database holds removals.

If you configure a register for local development, the same rules apply to it.

A running API compares the register with the database every 60 seconds. If they
no longer match, `GET /health/ready` answers 503, and the API stops within 30
seconds and does not start again until the cause is fixed. A register that only
becomes unreachable while the API runs does not stop it: this is logged, and new
removals take effect immediately while their entries wait in the database until
the register is back.

**Requirements.** The register must survive anything that happens to the
server and its backups:

- Keep it off the server and never restore or roll it back. It must not be the
  media storage, overlap with it or be on a volume that a restore replaces; with
  S3, use a separate bucket.
- Do not store anything else in its directory, or below its prefix with S3.
- The API only creates, reads and lists entries and never overwrites or deletes
  them. Give its credentials exactly these rights.
- With S3, enable Object Lock in compliance mode with a retention of at least
  `RHEMON_REDACTION_REGISTER_RETENTION_DAYS`.
- `RHEMON_REDACTION_REGISTER_RETENTION_DAYS` must be at least the age of the
  oldest backup or restore point you can restore, and at least 30.

**Local directory.** `local` is meant for installations without S3, such as
test installations. A directory on the disks of the server itself does not keep
the register off the server and protects it less than Object Lock; use S3 with
Object Lock for an installation with real content.

The API writes every entry to the subdirectory `redaction-register` of the
configured directory. Create both before the API starts, owned by user ID
`10001`, and make both append-only with `chattr +a`. A new subdirectory does
not inherit the attribute, so a subdirectory that the API creates itself is not
protected:

```sh
install -d -m 700 -o 10001 -g 10001 /srv/rhemon/redaction-register \
  /srv/rhemon/redaction-register/redaction-register
chattr +a /srv/rhemon/redaction-register \
  /srv/rhemon/redaction-register/redaction-register
```

With rootless Docker, use the host user ID that user ID `10001` of the container
maps to instead, for example `175536` if the subordinate user IDs of the user
that runs Docker start at `165536`.

What `chattr +a` protects:

- Entries cannot be deleted or renamed, and neither directory can be removed,
  except by root.
- The content of an existing entry can still be changed or truncated by the
  user that owns the files, because the attribute only protects the directory
  entries. The API never opens an existing entry for writing. To protect the
  content too, set `chattr +i` on finished entries as root, for example from a
  timer.
- The API writes each entry to a staging file `<name>#1` first and then links
  it to its name. With `chattr +a`, the staging file cannot be removed and stays
  as a second name of the same file, which takes no extra space. A repeated
  attempt to write an existing entry leaves another `#<number>` file with a
  small copy of the entry. The API ignores all of these files.
- root can remove the attribute and then change or delete everything, and the
  register is lost with the disks of the server.

With S3 Object Lock in compliance mode, by contrast, no user can change or
delete a stored version of an entry until its retention period ends, including
the owner of the bucket, and the register is stored off the server.

Mount the directory into the `api` and `migrate` services with a
`compose.override.yaml`, never as a Docker volume:

```yaml
services:
  api:
    volumes:
      - /srv/rhemon/redaction-register:/var/lib/rhemon/redaction-register
  migrate:
    volumes:
      - /srv/rhemon/redaction-register:/var/lib/rhemon/redaction-register
```

with `RHEMON_REDACTION_REGISTER_LOCAL_DIRECTORY=/var/lib/rhemon/redaction-register`
in `.env`.

**Commands.** They run with the settings of the `migrate` service:

- `docker compose run --rm migrate rhemon_api init-redaction-register` creates
  the register once for an installation and records media that was removed
  before. If it is interrupted, run it again; it then keeps the identity it finds
  and asks you to make sure that no other installation uses the location. It
  refuses if the location already holds entries, or if the database already has a
  register or removals. If the database already holds articles, media, profile
  documents or verified accounts other than the administrator, it also requires
  `--no-previous-register`. Use that option only for an installation that never
  had a register, and never after a restore: a new register forgets every earlier
  removal. With `--actor <username>`, the audit log records that verified
  account.
- `docker compose run --rm migrate rhemon_api reapply-redactions --actor <username>`
  applies every removal of the register to the database after a restore; see
  [Backup and restore](#backup-and-restore). The account must be verified in the
  restored database. Leave `--actor` out only if that database holds no verified
  account.
- `docker compose exec api rhemon_api check-redaction-case <case_reference>`
  shows the state of the removals of a report case and lists versions,
  translations and profiles to check by hand. If a register entry was lost, for
  example because it was deleted after its retention period, versions and drafts
  can hold that text again after a restore; versions listed as `renamed` hint at
  this.

### Resources and limits

The defaults suit a small installation. Change them only when you hit a limit
or need to save memory. All of them except
`RHEMON_SESSION_COOKIE_SECURE` are whole numbers.

#### Accounts

| Variable                                       | Default   |
| ---------------------------------------------- | --------- |
| `RHEMON_REGISTRATION_RESERVATION_HOURS`        | `24`      |
| `RHEMON_REGISTRATION_CLEANUP_INTERVAL_SECONDS` | `300`     |
| `RHEMON_PASSWORD_HASHING_CONCURRENCY`          | CPU cores |
| `RHEMON_PASSWORD_HASHING_QUEUE_LIMIT`          | `32`      |
| `RHEMON_PASSWORD_HASHING_MAX_WAIT_SECONDS`     | `5`       |

Unverified accounts reserve their username for
`RHEMON_REGISTRATION_RESERVATION_HOURS`; afterwards a new registration may
claim it. Expired registrations are deleted every
`RHEMON_REGISTRATION_CLEANUP_INTERVAL_SECONDS`. An email address becomes unique
once it is verified. Registrations and logins beyond the password hashing
capacity and queue limit are rejected with `503 service_busy`.

#### Sessions and cookies

| Variable                                  | Default             |
| ----------------------------------------- | ------------------- |
| `RHEMON_SESSION_IDLE_TIMEOUT_SECONDS`     | `604800` (7 days)   |
| `RHEMON_SESSION_LIFETIME_SECONDS`         | `2592000` (30 days) |
| `RHEMON_SESSION_MAX_PER_USER`             | `100`               |
| `RHEMON_SESSION_COOKIE_SECURE`            | `true`              |
| `RHEMON_SESSION_CLEANUP_INTERVAL_SECONDS` | `600`               |

Logging in with a username or verified email address starts a server-side
session. Only the SHA-256 hash of the session token is stored; the token itself
is sent in the HttpOnly cookie `__Host-rhemon_session`. A session expires after
`RHEMON_SESSION_IDLE_TIMEOUT_SECONDS` without activity and at the latest after
`RHEMON_SESSION_LIFETIME_SECONDS`. Logging in beyond
`RHEMON_SESSION_MAX_PER_USER` revokes the least recently used sessions.
State-changing requests authenticated by the cookie must send the session's
CSRF token in the `X-CSRF-Token` header.

`RHEMON_SESSION_COOKIE_SECURE=false` is only accepted when
`RHEMON_PUBLIC_APP_URL` is an `http` URL on `localhost`, `*.localhost` or a
loopback, private or link-local address, for development where browsers reject
secure cookies; the cookie is then named `rhemon_session`. Behind a
TLS-terminating reverse proxy, keep the default: the `Secure` attribute does
not depend on how the proxy reaches the API.

#### Rate limits

| Variable                                        | Default |
| ----------------------------------------------- | ------- |
| `RHEMON_REGISTRATION_RATE_LIMIT_REQUESTS`       | `10`    |
| `RHEMON_REGISTRATION_RATE_LIMIT_WINDOW_SECONDS` | `3600`  |
| `RHEMON_EMAIL_VERIFICATION_RATE_LIMIT_REQUESTS` | `10`    |
| `RHEMON_LOGIN_RATE_LIMIT_REQUESTS`              | `20`    |
| `RHEMON_LOGIN_RATE_LIMIT_WINDOW_SECONDS`        | `300`   |
| `RHEMON_LOGIN_IDENTIFIER_LIMIT`                 | `10`    |
| `RHEMON_LOGIN_IDENTIFIER_LIMIT_WINDOW_SECONDS`  | `900`   |

Registrations, email verification requests (confirmations and requests for a
new link) and login attempts are limited per client address; email
verification requests use `RHEMON_EMAIL_VERIFICATION_LIMIT_WINDOW_SECONDS` as
their window. Login
attempts are also limited per identifier. Password changes are limited to 5
per account in 15 minutes, and profile and badge changes to 30 per account in
10 minutes. An account can export its data 5 times per hour, one export at a
time, and an instance runs at most 4 exports at once. All of these limits are
held in memory per instance.

The web application limits page requests per client address: 30 at once, then
5 per second. This covers pages, the data requests of in-app navigation and
"not found" pages, but not `/api/*` and static assets. Over the limit, it
answers `429 Too Many Requests` with `Retry-After`. IPv6 clients are grouped by
their `/64` network. The client address comes from `X-Forwarded-For`, see
[Reverse proxy](#reverse-proxy). The limit protects against load and is not a
security boundary: it is held in memory per instance, so several instances
multiply it, and if no address can be determined or 10,000 clients are already
tracked, requests pass and a warning is logged. The values are fixed in the
code.

#### Articles

| Variable                                       | Default               |
| ---------------------------------------------- | --------------------- |
| `RHEMON_ARTICLE_CREATION_LIMIT`                | `20`                  |
| `RHEMON_ARTICLE_PUBLISH_LIMIT`                 | `120`                 |
| `RHEMON_ARTICLE_LIMIT_WINDOW_SECONDS`          | `3600`                |
| `RHEMON_ARTICLE_SNAPSHOT_QUOTA_BYTES`          | `268435456` (256 MiB) |
| `RHEMON_ARTICLE_SNAPSHOT_QUOTA_WINDOW_SECONDS` | `86400` (24 hours)    |
| `RHEMON_ARTICLE_DOCUMENT_WRITE_CONCURRENCY`    | `2`                   |

Each account may create `RHEMON_ARTICLE_CREATION_LIMIT` articles and publish
`RHEMON_ARTICLE_PUBLISH_LIMIT` revisions, including new articles, within
`RHEMON_ARTICLE_LIMIT_WINDOW_SECONDS`. The stored size of its revisions within
`RHEMON_ARTICLE_SNAPSHOT_QUOTA_WINDOW_SECONDS` may not exceed
`RHEMON_ARTICLE_SNAPSHOT_QUOTA_BYTES`. These limits are counted in the database,
so they apply across all instances. Each instance reads at most
`RHEMON_ARTICLE_DOCUMENT_WRITE_CONCURRENCY` article documents at a time and
answers further writes with `503 service_busy`; a large document can take
around 110 MiB of memory while it is processed.

`RHEMON_DOCUMENT_READ_MEMORY_BYTES` (default `536870912`, 512 MiB, at least
16 MiB) bounds the memory that each instance uses for reading article, draft
and profile documents. Reads that do not fit wait briefly and are then answered
with `503 service_busy` and a `Retry-After` header.

#### Bots

| Variable                              | Default               |
| ------------------------------------- | --------------------- |
| `RHEMON_BOT_LIMIT_PER_ACCOUNT`        | `5`                   |
| `RHEMON_BOT_ARTICLE_CREATION_LIMIT`   | `10`                  |
| `RHEMON_BOT_PUBLISH_LIMIT`            | `60`                  |
| `RHEMON_BOT_SNAPSHOT_QUOTA_BYTES`     | `134217728` (128 MiB) |
| `RHEMON_BOT_ARTICLE_COOLDOWN_SECONDS` | `600`                 |

Each account may own `RHEMON_BOT_LIMIT_PER_ACCOUNT` bots that are not retired.
All bots of one account together may create `RHEMON_BOT_ARTICLE_CREATION_LIMIT`
articles and publish `RHEMON_BOT_PUBLISH_LIMIT` revisions, including new
articles, within one hour, and store at most `RHEMON_BOT_SNAPSHOT_QUOTA_BYTES`
of revisions within 24 hours. These limits are counted in the database and are
separate from the `RHEMON_ARTICLE_*` limits of the owner's own account. After
an edit by one of them, the bots of that account wait
`RHEMON_BOT_ARTICLE_COOLDOWN_SECONDS` before they edit the same article again;
`0` turns this off. Bots use at most half of
`RHEMON_ARTICLE_DOCUMENT_WRITE_CONCURRENCY`, rounded down, and each bot writes
one document at a time. With a value below `2`, bots can read but not write:
the API logs `bots cannot write documents;
RHEMON_ARTICLE_DOCUMENT_WRITE_CONCURRENCY is below 2` when it starts and
answers bot writes with `503 bot_writes_unavailable`. From `2` on, bots can
publish. People always keep at least half of the capacity, so at least one
document write stays available to them. The right value depends on the memory
and CPU of the server and on load tests; no value is recommended for
production yet.

Bot requests are also limited to 300 a minute per bot and 600 a minute for all
bots of one account, of which 60 may be searches. These limits are fixed in the
code and held in memory per instance.

#### Drafts

| Variable                                 | Default             |
| ---------------------------------------- | ------------------- |
| `RHEMON_DRAFT_LIMIT`                     | `100`               |
| `RHEMON_DRAFT_QUOTA_BYTES`               | `52428800` (50 MiB) |
| `RHEMON_DRAFT_SAVE_LIMIT`                | `60`                |
| `RHEMON_DRAFT_SAVE_LIMIT_WINDOW_SECONDS` | `60`                |
| `RHEMON_DRAFT_DOCUMENT_CONCURRENCY`      | `2`                 |

Drafts are private to their owner. Each account may keep up to
`RHEMON_DRAFT_LIMIT` drafts, and the stored documents of all its drafts may not
exceed `RHEMON_DRAFT_QUOTA_BYTES`, measured as canonical, uncompressed bytes.
Both limits are counted in the database, so they apply across all instances and
restarts. Drafts never expire on their own.

Each account may create or save drafts `RHEMON_DRAFT_SAVE_LIMIT` times within
`RHEMON_DRAFT_SAVE_LIMIT_WINDOW_SECONDS`; this limit is held in memory per
instance. Each instance processes at most `RHEMON_DRAFT_DOCUMENT_CONCURRENCY`
draft documents at a time and answers further requests with
`503 service_busy`. In the worst case, an 8 MiB draft document can take around
170 MiB of memory while it is processed, and draft and article document
concurrency add up.

Publishing a draft counts against the `RHEMON_ARTICLE_*` limits exactly like
publishing directly.

#### Image uploads

| Variable                                  | Default                 |
| ----------------------------------------- | ----------------------- |
| `RHEMON_MEDIA_MAX_UPLOAD_BYTES`           | `20971520` (20 MiB)     |
| `RHEMON_MEDIA_MAX_PIXELS`                 | `40000000`              |
| `RHEMON_MEDIA_MAX_DIMENSION`              | `16384`                 |
| `RHEMON_MEDIA_QUOTA_BYTES`                | `2147483648` (2 GiB)    |
| `RHEMON_MEDIA_QUOTA_ITEMS`                | `5000`                  |
| `RHEMON_MEDIA_UPLOAD_CONCURRENCY`         | `4`                     |
| `RHEMON_MEDIA_ACCOUNT_UPLOAD_CONCURRENCY` | `2`                     |
| `RHEMON_MEDIA_PROCESSING_CONCURRENCY`     | `1`                     |
| `RHEMON_MEDIA_UPLOAD_TIMEOUT_SECONDS`     | `300`                   |
| `RHEMON_MEDIA_CLEANUP_INTERVAL_SECONDS`   | `600`                   |

Accounts upload JPEG, PNG and WebP images through the API. An upload may be at
most `RHEMON_MEDIA_MAX_UPLOAD_BYTES`, which cannot be set above 256 MiB, and
must arrive within `RHEMON_MEDIA_UPLOAD_TIMEOUT_SECONDS`. Images with more than
`RHEMON_MEDIA_MAX_PIXELS` pixels or a side longer than
`RHEMON_MEDIA_MAX_DIMENSION` pixels are rejected. The API processes uploads in
the background into variants with a longest side of at most 320, 1280 and 2560
pixels. Only these re-encoded variants are delivered, never the uploaded file,
so embedded metadata such as EXIF and GPS data is not published. Processing is
retried with increasing delays and given up after five attempts.

Each account may store up to `RHEMON_MEDIA_QUOTA_ITEMS` images whose uploaded
files add up to at most `RHEMON_MEDIA_QUOTA_BYTES`, and run
`RHEMON_MEDIA_ACCOUNT_UPLOAD_CONCURRENCY` uploads at a time. Failed uploads do
not count; removed images do. The quota is counted in the database, so it
applies across all instances. Each instance accepts
`RHEMON_MEDIA_UPLOAD_CONCURRENCY` uploads at a time, answers further uploads
with `503 service_busy` and processes `RHEMON_MEDIA_PROCESSING_CONCURRENCY`
images at a time.

Uploads and processing need memory. An upload is held in memory until it is
stored, which takes up to `RHEMON_MEDIA_UPLOAD_CONCURRENCY` times
`RHEMON_MEDIA_MAX_UPLOAD_BYTES` (80 MiB by default), and decoding an image may
allocate up to 8 bytes per allowed pixel (about 320 MB by default) for each
image processed at the same time.

Every `RHEMON_MEDIA_CLEANUP_INTERVAL_SECONDS`, the API deletes uploads that
were abandoned for twice the upload timeout, uploads whose processing failed
more than 24 hours ago, and leftover temporary files. The same clean-up deletes
stored files that no image refers to anymore, for example after an account
deleted an unpublished image, in two steps:

1. A file is retired once no image refers to it and at least 24 hours have
   passed since an upload or its processing last registered it. This period
   does not start when the image is deleted, so the file of an older image can
   be retired by the next clean-up.
2. A retired file stays in the media storage for another 24 hours and is
   deleted by the next clean-up after that. It is never used again; if the same
   content is uploaded once more, it is stored as a new file.

Both periods are fixed. Failed deletions are repeated at intervals that grow to
one day until they succeed. From the eighth failed attempt on, the API logs the
warning `retired media blobs cannot be deleted from the media storage`; check
the write and delete permissions and any retention rules of the storage then.

### Legal pages

| Variable                  | Default |
| ------------------------- | ------- |
| `RHEMON_TERMS_URL`        | none    |
| `RHEMON_PRIVACY_URL`      | none    |
| `RHEMON_LEGAL_NOTICE_URL` | none    |

These optional variables of the web application add links to the terms of
service, privacy policy and legal notice of the instance to the footer. Each
must be a complete `http` or `https` address without credentials; the web
application does not start with an invalid one. Without an address, the footer
shows no link to that page.

Rhemon does not provide these pages. The operator of each instance is
responsible for their content and for deciding which of them the instance needs.

### Source code

| Variable                 | Default                                   |
| ------------------------ | ----------------------------------------- |
| `RHEMON_SOURCE_CODE_URL` | `https://github.com/rhemonproject/rhemon` |

The footer links to the source code of the running version. Without a value it
points to the official repository. If you run a modified version, set this
variable to the address of your source code, because the AGPL requires that
users of the instance can get the source of the version they use. The same
rules as for the legal pages apply: a complete `http` or `https` address
without credentials, and the web application does not start with an invalid
one.

### Studio

| Variable                | Default |
| ----------------------- | ------- |
| `RHEMON_STUDIO_ENABLED` | `false` |

Studio, the visual article editor, and the simple editor are available only when
this variable of the web application is exactly `true`. Without a value, or with
`false`, both stay off: their pages answer `404`, articles show no link to them,
and versions cannot be restored or changes undone in the browser. Any other
value stops the web application from starting, so a mistyped value never turns
the editors on.

The switch only affects the web application. Verified accounts can publish
through the API either way.

## First administrator

Permissions are defined by the server and granted through roles; an account or
bot can hold several roles. Nobody can grant a permission they do not hold, and
roles and role assignments can only be changed where they affect accounts whose
permissions do not exceed the caller's. Changes to roles are recorded in an
audit log that the API cannot alter.

To grant the first administrator, register and verify an account, then run
the following on the server. Without a working mail transport, confirm the
account with `verify-account`, see [Account support](#account-support).

```sh
rhemon_api grant-administrator <username>
```

With Docker Compose, run
`docker compose exec api rhemon_api grant-administrator <username>`. The
command assigns the `Administrator` role, which holds every permission, and
also adds permissions to that role when an upgrade introduces new ones. It
refuses to complete an existing `Administrator` role that lacks permissions
while other accounts hold it. Access to the server is the root of trust; there
is no HTTP endpoint for creating the first administrator.

### New permissions after an upgrade

Existing administrators do not receive permissions that an upgrade introduces
until the command runs again. Upgrades have added these permissions:

| Permission                | Allows                                                        |
| ------------------------- | ------------------------------------------------------------- |
| `media.remove`            | removing an image so that it is no longer delivered           |
| `reports.manage`          | handling reports                                              |
| `content.redact`          | permanently removing content, also from earlier versions      |
| `accounts.restrict`       | restricting accounts and bots, and lifting restrictions       |
| `articles.protect`        | protecting articles from changes, and lifting the protection  |
| `articles.edit_protected` | changing articles while they are protected                    |
| `discussions.moderate`    | removing comments and showing removed comments again          |
| `instance.configure`      | changing access and registration                              |
| `accounts.admit`          | admitting accounts to a private installation                  |
| `invitations.manage`      | creating and revoking invitations                             |
| `bots.manage`             | reviewing bots, granting write access and disabling bots      |
| `system.view`             | viewing the status of the database, search and queues         |

Installations set up before one of them need to run the command once more for
an existing administrator:

```sh
docker compose exec api rhemon_api grant-administrator <username>
```

If other accounts also hold the `Administrator` role, the command refuses to
change it and the role keeps its current permissions. Adding new permissions to
a role held by several administrators needs a controlled migration step that is
planned and reviewed separately for the installation; there is no general
procedure for it yet.

## Account support

Two commands help when someone cannot help themselves. Run them with
`docker compose exec api rhemon_api <command>`. Both are recorded in the audit
log without an acting account.

- `verify-account <username>` confirms the email address of a registration that
  has not been confirmed yet, for example when the confirmation email does not
  arrive. It only works while the registration has not expired, and refuses if
  another account has already confirmed the same address.
- `issue-password-reset <username>` prints a password reset link for a
  confirmed account. The link can be used once within 30 minutes. The command
  signs out every session of the account and makes earlier reset links stop
  working. Nobody sets a password for someone else.

The reset link is printed to the terminal and works like a password until it is
used or expires. Do not run the command where its output is captured in logs,
and give the link only to the account holder, through a channel you trust.
Neither command admits an account to a private installation, see
[Admissions](#admissions).

## Access and registration

A new installation is public and has open registration. Two settings change
this. They are stored in the database, not in `.env`, apply to the next request
without a restart and are changed with the commands below.

| Setting      | Values                              | Default  |
| ------------ | ----------------------------------- | -------- |
| Access       | `public`, `private`                 | `public` |
| Registration | `open`, `invitation-only`, `closed` | `open`   |

- **Public:** anyone can read the installation.
- **Private:** the API only answers accounts that are signed in and admitted.
  Without a session, it still answers the health checks, `GET /api/v1/instance`,
  registration, sign-in, email confirmation, password reset and the
  [report form](#reports). A signed-in account without an admission can still
  reach its own account, password, sessions, permissions, restriction and data
  export.
- **Open:** anyone can register. On a private installation, a new account then
  waits until it is admitted.
- **Invitation only:** registration needs an invitation code, and the new
  account is admitted.
- **Closed:** nobody can register, not even with a code.

On a private installation, the web application sends visitors who are not
signed in or not admitted to an access page at `/access`. There they can sign
in, enter an invitation code or, with open registration, create an account that
waits for admission. Invitation links open `/invite`, which checks the code
without using it up. Help pages, the report form, sign-in, registration, email
confirmation and password reset stay reachable without an admission. An account
that waits for admission can also open its account, preferences, security and
sessions settings.

The API decides who may read: the access page only guides people. Pages of a
private installation are sent with `Cache-Control: private, no-store`. If the
web application cannot read the settings from `GET /api/v1/instance`, it sends
its pages the same way, shows no access page, and the API still refuses content
to visitors without an admission. Caching on a public installation does not
change.

### Commands

Run them with `docker compose exec api rhemon_api <command>`. If the API does
not start, use `docker compose run --rm --no-deps api rhemon_api <command>`
instead.

- `show-instance-access` shows both settings.
- `configure-instance-access [--access private|public] [--registration closed|invitation-only|open]`
  changes one or both settings.
- `admit-account <username>` admits an account, `admit-verified-accounts` every
  account with a confirmed email address.
- `withdraw-admission <username>` withdraws an admission.
- `create-invitation [--email <address>] [--expires-in-days <n>] [--note <text>]`
  creates an invitation.
- `list-invitations [--status <status>]` lists invitations, and
  `revoke-invitation <id>` revokes one.

Changes made with these commands are recorded in the audit log without an
acting account. Accounts with the permissions `instance.configure`,
`accounts.admit` and `invitations.manage` can make the same changes through
the API or in Console, the administration area at `/console`:

| Console page                         | Permission           |
| ------------------------------------ | -------------------- |
| Access settings (`/console/access`)  | `instance.configure` |
| Invitations (`/console/invitations`) | `invitations.manage` |
| Admissions (`/console/admissions`)   | `accounts.admit`     |

The admission of a single account can also be changed on its page under
Accounts. Console shows the code and link of a new invitation only once, right
after it is created. Before Rhemon becomes private, Console lists the
consequences and asks for a confirmation. These changes are recorded in the
audit log with the acting account.

### Making an installation private

1. Run `grant-administrator` for your account, so that it holds the new
   permissions, see
   [New permissions after an upgrade](#new-permissions-after-an-upgrade).
2. Admit that account with `admit-account <username>`, or every existing
   account with a confirmed email address with `admit-verified-accounts`.
3. Run
   `configure-instance-access --access private --registration invitation-only`.

The switch is refused while no unrestricted administrator is admitted, and the
last admitted administrator cannot lose the admission while the installation
is private. Combine `private` only with `invitation-only` or `closed`: with open
registration, the registration form reveals which usernames already exist.

After the switch, browsers and any shared cache in front of Caddy can still
serve public responses they stored for up to 60 seconds, and the report contact
for up to 5 minutes. The Compose stack has no shared cache.

If nobody can get in any more, run `grant-administrator <username>`,
`admit-account <username>`, or
`configure-instance-access --access public`.

### Invitations

`create-invitation` prints the code and a link to
`RHEMON_PUBLIC_APP_URL/invite#code=…` once; they cannot be shown again. If a
code is lost, revoke the invitation and create a new one. Rhemon does not send
invitations itself, so pass the code on through a private channel. Run the
command with `docker compose exec`, whose output does not end up in the
container logs.

- With `--email`, only an account that registers with that address can use the
  invitation. Without it, anyone who has the code can use it once.
- `--expires-in-days` takes 1 to 3650 days. Without it, the invitation does not
  expire.
- The address and the note are deleted 30 days after the invitation was used by
  a confirmed account, revoked or expired.
- If the account that used an invitation does not confirm its email address in
  time and is removed, the invitation can be used again.
- `list-invitations --status` takes `active`, `pending-verification`,
  `redeemed`, `expired` or `revoked`.

### Admissions

An admission only allows an account to use a private installation. It grants
no permissions and does not lift a restriction.
`admit-account` and `admit-verified-accounts` only admit user accounts with a
confirmed email address. An account that registers with an invitation code is
admitted when it registers, before it confirms its address. A withdrawn
admission applies to the next request; the account's sessions remain but only
reach its own account and data. While the installation is public, admissions
have no effect, so you can prepare them before the switch.

## Backup and restore

A complete backup consists of the PostgreSQL database and the media storage.
Both must be copied while nothing writes to them, so stop the API before the
database dump and start it again only after the media storage has been copied.
While it runs, the API keeps adding and deleting files, so a dump and a copy of
the media storage would not reliably match. The waiting periods before files
are deleted do not change this.

Stop every API instance that uses the same database or media storage,
including instances on other servers. Background jobs such as image processing
and clean-up run inside the API, so they stop with it. Also pause your own
scripts or tools that write to either of them. Rhemon is unavailable until the
API is running again.

The search index does not need a backup. After a restore, the API rebuilds it
from PostgreSQL, see
[Outages and rebuilding the index](#outages-and-rebuilding-the-index).

Keep the dump and the media copy together and always restore both from the same
backup. Back up your `.env` and override files separately; they contain
credentials, `RHEMON_EMAIL_VERIFICATION_HASH_KEY` and
`RHEMON_REPORT_ENCRYPTION_KEY`, which should not be stored with the database
backup. Without the report key, the case files in a restored database cannot
be read.

With the Compose stack and local media storage, these commands write
`rhemon.dump` and `rhemon-media.tar.gz` to the current directory. PostgreSQL
must be running; if you stopped the whole stack, start it alone first with
`docker compose up --detach --wait postgres`. If a step fails, start the API
again and repeat the whole backup.

```sh
docker compose stop api
docker compose exec -T postgres \
  sh -c 'pg_dump --username="$POSTGRES_USER" --format=custom "$POSTGRES_DB"' > rhemon.dump
docker compose run --rm --no-deps -T api \
  tar --create --gzip --directory /var/lib/rhemon/media . > rhemon-media.tar.gz
docker compose start api
```

To restore into a new installation with empty volumes, create the containers
and volumes, start PostgreSQL alone, restore both backups and then start the
stack:

```sh
docker compose create
docker compose up --detach --wait postgres
docker compose exec -T postgres \
  sh -c 'pg_restore --username="$POSTGRES_USER" --dbname="$POSTGRES_DB" --no-owner' < rhemon.dump
docker compose exec -T postgres sh /docker-entrypoint-initdb.d/20-create-api-role.sh
docker compose run --rm --no-deps -T api \
  tar --extract --gzip --directory /var/lib/rhemon/media < rhemon-media.tar.gz
docker compose up --detach
```

`pg_restore` expects an empty database; the API must not start before the
restore, because it would create the schema itself. `pg_restore` creates the
tables as `POSTGRES_USER`; the script that follows hands them to the API's
role, see [Database](#database). With `compose.production.yaml`, the final
`docker compose up` runs `migrate` first, which grants the runtime role its
rights on the restored tables.

A backup may predate removals of text or media. With a
[redaction register](#redaction-register), apply them again after the restore
and before the stack starts, by running this instead of the final
`docker compose up --detach`:

```sh
docker compose run --rm migrate rhemon_api reapply-redactions --actor <username>
docker compose up --detach
```

Without it, the API refuses to start. The command checks its own result: it ends
with `verified N register entries`, or fails and lists the removals that are
still outstanding. If it fails or is interrupted, run it again; until it
succeeds, the API does not start. In its output:

- `open copy of` names another article or profile that still contains the same
  element, for example a translation. Check it by hand.
- `missing addresses` counts removed addresses that did not exist yet when the
  backup was made. The register does not store their text, so the restored
  database cannot reserve them, and someone could choose them again.
- `removed every earlier address` appears if the backup is older than the
  redaction feature and the recorded address could not be told apart from the
  other addresses of that article. The article then loses all of them except
  neutral ones.
- `unresolved 1` for a profile means that the restored profile document held none
  of the recorded elements, so it could not be checked. The document is private
  until its owner publishes it anew. The audit log names the profile.

Comments that were deleted or removed after the backup are deleted or removed
again. Text that an author only edited out of a comment is not recorded and can
return with the backup; deleting the comment is the reliable way to remove it.

If media was removed on its own with a case reference, and not as part of a
redaction, a restore from an older backup keeps the media removed but loses the
case reference.

If a removed address is the current one in the backup, the article gets a neutral
address such as `removed-25686a698a06`, which can be changed afterwards.

The register itself is never part of a backup and is never restored.

Once the stack runs again, and after `reapply-redactions` if you use it, update
the article previews so that the article list matches the restored articles:

```sh
docker compose exec api rhemon_api rebuild-article-previews
```

With S3 storage, copy the whole bucket with your provider's tools instead of the
volume, also while every API instance is stopped, and restore it into the
bucket the new installation uses.

## Upgrading

Keep your existing `.env`, including the project name and the database values,
and do not replace it with `.env.example`. Compose now has defaults for the
database names, the ports and the OpenSearch heap, see
[Running with Docker Compose](#running-with-docker-compose). Values in your
`.env` still take precedence, so do not remove a line whose value differs from
the default.

The API applies database migrations when it starts, or with
`compose.production.yaml` the `migrate` service before it. Upgrade in this
order:

1. Check out the new version and build it. The old version keeps running, which
   keeps the downtime short.

   ```sh
   docker compose build
   ```

2. Stop every API instance, including instances on other servers.

   ```sh
   docker compose stop api
   ```

3. Create a complete backup of the database and the media storage as described
   in [Backup and restore](#backup-and-restore), but leave out the final
   `docker compose start api`. Continue only after every step of the backup has
   succeeded.
4. Start the new version. Its first start migrates the database.

   ```sh
   docker compose up --detach
   ```

**With `compose.production.yaml`,** step 1 means building or loading the
images of the new version under a new tag, see [Images](#images), and checking
out the new version. Change `RHEMON_IMAGE_TAG` only right before step 4;
`docker compose up` then starts the new images. Keep the images of the old
version until the new one runs correctly. To return to the old version below,
check out the old version and set `RHEMON_IMAGE_TAG` back to its tag instead of
running `docker compose build`.

**If something fails before step 4,** the database has not been migrated.
`docker compose start api` starts the existing container again, which still
runs the old version. Do not use `docker compose up` for this, because it starts
the new version. Repeat the upgrade from step 2 later, with a new backup.

**If something fails from step 4 on,** treat the database as migrated, even if
the new version did not start. To return to the old version:

1. Make sure that the backup from step 3 is complete and stored outside the
   Docker volumes. Everything written after it will be lost.
2. Check out the old version and run `docker compose build`.
3. Remove the containers and volumes with `docker compose down --volumes`. This
   deletes the current database and the local media storage.
4. Restore the database and the media storage as described in
   [Backup and restore](#backup-and-restore). With S3 storage, restore the
   bucket from the same backup.

### Reports upgrade

From this version on, the API outside local development does not start without
a report contact and `RHEMON_REPORT_ENCRYPTION_KEY`, and Compose with
`compose.production.yaml` stops every command without the key. Before step 1,
add `RHEMON_REPORT_EMAIL`, `RHEMON_REPORT_URL` or both and the key to `.env`,
see [Reports](#reports). After step 4, run `grant-administrator` once more so
that the administrator receives `reports.manage`, see
[New permissions after an upgrade](#new-permissions-after-an-upgrade).

### Redaction register upgrade

With `compose.production.yaml`, the API now requires a
[redaction register](#redaction-register), and Compose stops every command
until `RHEMON_REDACTION_REGISTER_STORAGE` is set. Before step 1, prepare the
storage and add its settings to `.env`. After step 3 and before step 4, apply
the migrations and create the register:

```sh
docker compose run --rm migrate
docker compose run --rm migrate rhemon_api init-redaction-register --no-previous-register
```

If this installation already has a register, run only the first command. After
step 4, run `grant-administrator` once more so that the administrator receives
`content.redact`, see
[New permissions after an upgrade](#new-permissions-after-an-upgrade).

### Discussions upgrade

From this version on, the [redaction register](#redaction-register) also holds
entries for deleted and removed comments. Versions before it do not know these
entries and refuse to start with a register that contains one. Once a comment
has been deleted or removed, returning to such a version is no longer possible
with that register, not even with a backup. Do not delete entries or replace the
register to get around this; if the new version has a problem, upgrade to a
version that fixes it. Check the new version before you open it to users again.

After step 4, run `grant-administrator` once more so that the administrator
receives `discussions.moderate`, see
[New permissions after an upgrade](#new-permissions-after-an-upgrade).

### Instance access upgrade

From this version on, an installation can be made private and registration can
require an invitation, see [Access and registration](#access-and-registration).
After the upgrade, every installation stays public with open registration, so
nothing changes until you run `configure-instance-access`.

After step 4, run `grant-administrator` once more so that the administrator
receives `instance.configure`, `accounts.admit` and `invitations.manage`, see
[New permissions after an upgrade](#new-permissions-after-an-upgrade).

### Article previews upgrade

From this version on, the article list shows a short preview of each article.
New publications get their preview immediately; existing articles appear
without one until you fill them in once after step 4:

```sh
docker compose exec api rhemon_api rebuild-article-previews
```

The command only fills in missing or outdated previews, one article at a time.
It creates no versions, no entries in the recent changes and no notifications,
and it is safe to run again at any time. It ends with
`updated N article previews; M articles could not be read`.

### Bots upgrade

From this version on, accounts can create bots in the Developer section of
their settings or through the API, see
[Bots](#bots) for their limits. A bot can only read until the moderation team
grants it write access. Accounts with `bots.manage` review bots in Console at
`/console/bots` or through the API. New accounts can no longer register a
username that ends in `bot`; existing accounts keep their names.

After step 4, run `grant-administrator` once more so that the administrator
receives `bots.manage`, see
[New permissions after an upgrade](#new-permissions-after-an-upgrade).

### System status upgrade

From this version on, `GET /api/v1/instance/status` reports the state of the
database, search, the takedown register and the background queues, as seen by
the API instance that answers. Accounts with `system.view` see it in Console at
`/console/system`. Without email delivery, the email queues show as `disabled`.

After step 4, run `grant-administrator` once more so that the administrator
receives `system.view`, see
[New permissions after an upgrade](#new-permissions-after-an-upgrade). Until
then, nobody holds every permission, so the installation cannot be made private
(`last_administrator`) and the protection of the last administrator does
not apply.

The migrations `20261226090000`, `20261226090100` and `20261226090200` add six
indexes to comments, users, media and identities. Each migration runs in one
transaction and blocks writes, but not reads, to these tables while it builds
its indexes. In a test with one CPU and 768 MB of memory, each migration took at
most 45 ms with 50,000 comments, 10,000 accounts and 20,000 media files. With
1 million comments and 200,000 accounts and media files, the comment migration
took about 1.2 seconds. Large installations therefore see short pauses in
writes while `migrate` runs.

### Runtime role upgrade

With `compose.production.yaml`, the API now connects with a separate runtime
role, see [Separate runtime role](#separate-runtime-role). The previous API
role `RHEMON_DATABASE_USER` keeps owning the schema and becomes the role that
applies migrations. Compose stops every command until the runtime role is
configured, and PostgreSQL only runs `create-api-role.sh` when it creates its
volume, so an existing installation creates the role once by hand:

1. Before step 1, add `RHEMON_DATABASE_RUNTIME_PASSWORD` to `.env`. The role is
   called `rhemon_runtime` unless you set `RHEMON_DATABASE_RUNTIME_USER`.
2. After step 3 and before step 4, start PostgreSQL with the new settings and
   create the role:

   ```sh
   docker compose up --detach --wait postgres
   docker compose exec -T postgres sh /docker-entrypoint-initdb.d/20-create-api-role.sh
   ```

3. Continue with step 4. `migrate` applies the migrations, grants the runtime
   role its rights, and only then does the API start.

### Database role upgrade

Earlier versions connected the API as `POSTGRES_USER`, a superuser. The Compose
file now requires `RHEMON_DATABASE_PASSWORD` and stops every command until it
is set. PostgreSQL only creates the API's role when it creates its volume, so
an existing installation creates it once by hand:

1. Before step 1, add `RHEMON_DATABASE_PASSWORD` to `.env`, a long random
   password of letters and digits. The role is called `rhemon_api` unless you
   set `RHEMON_DATABASE_USER`; it must differ from `POSTGRES_USER`.
2. After step 3 and before step 4, start PostgreSQL with the new settings and
   create the role:

   ```sh
   docker compose up --detach --wait postgres
   docker compose exec -T postgres sh /docker-entrypoint-initdb.d/20-create-api-role.sh
   ```

3. Continue with step 4. The API now connects with the new role and the
   tables it owns.

An older version still connects as `POSTGRES_USER`, so returning to it needs
no change to the role.

### Media storage upgrade

The migration `20261218270000_add_media_blob_generations` changes how media
files are tracked. When you upgrade from a version without it:

- Stop every running API instance before the first instance of the new version
  starts; a rolling upgrade is not possible. An old instance that keeps running
  fails to accept uploads and cannot deliver newly stored images.
- The old version cannot be used with the migrated database. The only way back
  is to restore the database and the media storage from the backup made before
  the upgrade.
- Existing files stay where they are and nothing has to be moved. Images that
  were being processed when the API stopped are processed again after the start.

### Search upgrade

The migration `20261219110000_create_article_search_outbox` adds the article
search. When you upgrade from a version without it:

- With the Compose stack, check the [resources](#resources-for-opensearch)
  first. OpenSearch is a new service that starts in step 4; run
  `docker compose pull opensearch` before step 2 to keep the downtime short.
- Without the Compose stack, search stays off and answers with
  `503 search_not_configured` until you set `RHEMON_SEARCH_PROVIDER`.
- Existing articles are indexed in the background after the start. Search
  answers with `503 search_unavailable` until this is done; everything else
  works.
- The old version does not start with the migrated database. To return to it,
  restore the backup as described above. Its Compose file does not know
  OpenSearch, so add `--remove-orphans` to the `docker compose down` command and
  delete the index with `docker volume rm <project>_opensearch-data`.

The migration `20261220120000_track_search_index_builds` lets search continue
while a new index is built. Before you start a version with it for the first
time, stop every older API instance, including processes outside Compose. An
older instance that keeps running can trigger index rebuilds again and again.

Later versions may change the structure of the index. An older API instance that
does not know the new structure can search the old index for about 10 minutes
after the switch, but does not find articles changed since then. After that, its
searches answer with `503 search_unavailable` until you upgrade it. This window
does not replace stopping every instance in step 2.

## Current limitations

- Images can be uploaded in the editors, which are off by default, or through
  the API; the reader shows them once they are published.
- Only JPEG, PNG and WebP images are supported; GIF, SVG, video and audio are
  not.
- Images removed by moderation keep their files and still count towards the
  quota of their owner. Do not delete files from the media storage by hand.
- Rhemon cannot move media between local storage and S3.
- Rate limits are held in memory per instance, so Rhemon is meant to run as a
  single API instance; several instances would also need shared media storage
  such as S3.
- There is no built-in backup schedule and no export or import of a whole
  installation; use the commands in [Backup and restore](#backup-and-restore).
- The export of account data links to uploaded images, but does not contain the
  image files.
- Exporting a very large account over a slow connection can fail, because Caddy
  limits the time for a response, see [Reverse proxy](#reverse-proxy).
- Without `compose.production.yaml`, the API's database role owns the tables,
  so it could change or remove the triggers that keep the audit log and the
  revision history unchangeable. With it, the API runs with a separate runtime
  role, see [Separate runtime role](#separate-runtime-role).

## Health checks

- `GET /health/live` reports whether the process is running.
- `GET /health/ready` reports whether the database is reachable and still
  matches the [redaction register](#redaction-register), and whether every
  background task is still running. If a task such as sending emails,
  processing images or updating the search index stops, it answers 503 with
  the code `background_task_stopped`, and the API stops within 30 seconds.
  `compose.production.yaml` then starts it again; the development stack does
  not.

Both are served by the API outside `/api/`, so the Caddy configuration of the
Compose stack does not forward them.

## Security notes

- Keep `.env` files, `RHEMON_SMTP_URL`, database credentials,
  `RHEMON_MEDIA_S3_SECRET_ACCESS_KEY`, `RHEMON_OPENSEARCH_PASSWORD`,
  `RHEMON_EMAIL_VERIFICATION_HASH_KEY`, `RHEMON_REPORT_ENCRYPTION_KEY` and
  `RHEMON_REDACTION_REGISTER_S3_SECRET_ACCESS_KEY` out of version control and
  logs.
- Keep `RHEMON_SESSION_COOKIE_SECURE` at its default whenever Rhemon is served
  over HTTPS.
- List only your own reverse proxies in `RHEMON_TRUSTED_PROXIES`; otherwise
  clients can choose the address that rate limits see.
- Report vulnerabilities privately as described in [SECURITY.md](SECURITY.md).

The endpoints of the API are documented in
[`rhemon_docs/openapi.yaml`](rhemon_docs/openapi.yaml).
