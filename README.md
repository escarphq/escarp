<p align="center">
  <img src=".github/assets/banner-light.svg#gh-light-mode-only" alt="Escarp. Every documentable subject has a place." width="100%">
  <img src=".github/assets/banner-dark.svg#gh-dark-mode-only" alt="Escarp. Every documentable subject has a place." width="100%">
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
> yet. The [development status](#development-status) shows what already works.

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
- **Self-hostable.** A small installation runs on a single server and does not
  depend on services operated by the Escarp project.
- **Accessible.** Semantic HTML, a consistent reader view and layouts that
  reflow on small screens and at high zoom levels.

Articles are stored in an open, versioned document format that keeps content
separate from design. However an article is laid out, its reading order,
headings and citations stay intact.

## Studio, Console and the developer platform

**Escarp Studio** will be the editor for articles: a simple mode for text,
sources and corrections, and a canvas mode for layers, free positioning and
responsive layouts, with collaborative editing in both. Studio is being
designed and is not available yet.

**Escarp Console** will be the workspace for moderation and instance
administration. It is planned; the roles, permissions and audit log it builds
on already exist in the API.

**The developer platform** will let others build bots, clients and integrations
with application registration, scoped bot credentials, OAuth2, webhooks and
WebSocket events. It is planned. The first endpoints of the versioned REST API
are available and described in [OpenAPI](escarp_docs/openapi.yaml).

## Development status

Available on `main`:

- Accounts with email verification, sessions, account settings and public
  profiles in the API.
- Roles, permissions and an append-only audit log.
- An API for creating articles and publishing revisions, with conflict
  detection for concurrent edits.
- Image uploads in the API, processed into resized variants and stored in a
  local directory or S3-compatible object storage.
- The canonical article document model.
- A web application with an article reader, sign-in and account settings.

Not available yet:

- The homepage and the reader only show sample articles in development builds;
  they are not connected to the articles API yet.
- Studio, Console and the developer platform.
- Search, video and audio, categories, discussions, watchlists, translations
  and change proposals.

Work in progress is tracked in
[open pull requests](https://github.com/escarphq/escarp/pulls).

## Technology

| Area            | Stack                                 |
| --------------- | ------------------------------------- |
| API             | Rust, Axum, Tokio, SQLx               |
| Database        | PostgreSQL                            |
| Document model  | Rust (`escarp_core`)                  |
| Web application | SvelteKit, Svelte 5, TypeScript, Vite |
| Deployment      | Docker Compose, Caddy                 |

## Self-hosting

Escarp is built to run on your own server. To start the current stack locally:

```sh
docker compose up --build
```

The web application is then available on `http://localhost:3000`. Escarp is not
ready for production use yet. **[SELF_HOSTING.md](SELF_HOSTING.md)** covers the
stack, the difference between development and production, every configuration
setting, media storage, backups and the setup of the first administrator.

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
