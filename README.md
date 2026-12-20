<p align="center">
  <img src=".github/assets/banner-light.svg#gh-light-mode-only" alt="Rhemon. Knowledge worth knowing." width="100%">
  <img src=".github/assets/banner-dark.svg#gh-dark-mode-only" alt="Rhemon. Knowledge worth knowing." width="100%">
</p>

<p align="center">
  <a href="https://github.com/rhemonproject/rhemon/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/rhemonproject/rhemon/ci.yml?branch=main&label=CI" alt="CI status"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-AGPL--3.0--only-555" alt="License: AGPL-3.0-only"></a>
  <img src="https://img.shields.io/badge/status-pre--alpha-c2410c" alt="Status: pre-alpha">
</p>

Rhemon is an independent, open-source encyclopedia built around the creation,
design and sharing of knowledge.

- Open knowledge without notability barriers.
- Flexible editing and creative article design.
- Multilingual content and transparent revision history.
- Open document format and public API.
- Self-hostable, ad-free and privacy-conscious.

## Status

Rhemon is currently in pre-alpha. No public instance or releases are available
yet.

## Running Rhemon

To start a new installation of the current stack locally:

```sh
cp .env.example .env
docker compose up --build
```

The web application is then available on `http://localhost:3000`. Rhemon is not
ready for production use. [SELF_HOSTING.md](SELF_HOSTING.md) explains how to run
your own instance, including configuration, media storage, backups and the
first administrator.

If you already run an installation, keep your `.env` and follow
[Upgrading](SELF_HOSTING.md#upgrading) instead.

## Development

The API is written in Rust with Axum and PostgreSQL, and the web application in
SvelteKit and TypeScript. `rhemon_core` defines the article document format
that both of them follow. The public API is described in
[OpenAPI](rhemon_docs/openapi.yaml).

Contributions are welcome. [CONTRIBUTING.md](CONTRIBUTING.md) covers the
development setup, checks and review process, and questions and ideas belong in
[Discussions](https://github.com/rhemonproject/rhemon/discussions). Please report
security vulnerabilities privately as described in [SECURITY.md](SECURITY.md),
never in public issues.

## License

Rhemon is licensed under the
[GNU Affero General Public License v3.0 only](LICENSE). Encyclopedia content
is intended to be published under CC BY-SA 4.0. Media and other third-party
assets keep their own licenses; the bundled fonts are licensed under the SIL
Open Font License, stored next to them.
