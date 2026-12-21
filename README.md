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

Rhemon is in pre-alpha. There is no public instance and there are no releases.
The platform is not ready for production use, and breaking changes are
expected.

Reading, search, accounts, revision history with comparisons and recent changes
already work. Both editors, Rhemon Studio for designing articles and a simple
editor for their content, are part of the code but switched off by default, so
articles cannot be written in the browser yet. Rhemon Console, the workspace for
moderation and administration, covers reports, accounts and roles, article
protection, permanent removals and the audit log. Every article has a discussion,
and signed-in readers can watch articles, get notifications within Rhemon and
export their account data. Other features are missing, for example account
deletion.

## Components

- **Web application** (`rhemon_app`): the public site for reading, searching
  and managing an account, built with SvelteKit.
- **API** (`rhemon_api`): the HTTP API and the only way to reach the data,
  built with Rust, Axum and PostgreSQL. The [API
  description](rhemon_docs/openapi.yaml) follows OpenAPI.
- **Document model** (`rhemon_core`): the open, versioned format in which
  articles are stored. It separates content from design.
- **Rhemon Studio**: the visual article editor, part of the web application
  together with a simple editor for text, images and sources. Both are in
  development and disabled unless an operator turns them on.
- **Rhemon Console**: the workspace for moderation and administration, part of
  the web application and still being extended.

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

## Development and community

[CONTRIBUTING.md](CONTRIBUTING.md) covers the development setup, checks and
review process. Questions and ideas belong in
[Discussions](https://github.com/rhemonproject/rhemon/discussions). You can
also help without writing code, for example by reporting errors or giving
feedback.

- [Code of conduct](CODE_OF_CONDUCT.md): how we treat each other in the
  project's GitHub spaces.
- [Security policy](SECURITY.md): please report vulnerabilities privately,
  never in public issues.
- [Self-hosting](SELF_HOSTING.md): running your own instance.

## License

Rhemon is licensed under the
[GNU Affero General Public License v3.0 only](LICENSE). Encyclopedia content
is intended to be published under CC BY-SA 4.0. Media and other third-party
assets keep their own licenses; the bundled fonts are licensed under the SIL
Open Font License, stored next to them.
