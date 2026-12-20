<p align="center">
  <img src=".github/assets/banner-light.svg#gh-light-mode-only" alt="Rhemon. Knowledge worth knowing." width="100%">
  <img src=".github/assets/banner-dark.svg#gh-dark-mode-only" alt="Rhemon. Knowledge worth knowing." width="100%">
</p>

<p align="center">
  <a href="https://github.com/rhemonproject/rhemon/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/rhemonproject/rhemon/ci.yml?branch=main&label=CI" alt="CI status"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-AGPL--3.0--only-555" alt="License: AGPL-3.0-only"></a>
  <img src="https://img.shields.io/badge/status-pre--alpha-c2410c" alt="Status: pre-alpha">
</p>

Rhemon is an independent, open-source encyclopedia. It does not ask whether a
subject is notable enough, only whether it can be documented: anything that can
be described accurately and backed by sources has a place, whether or not it is
popular, commercially successful or widely known. Quality, privacy and
moderation rules still apply.

What sets Rhemon apart is that an article is also a designed page. With Rhemon
Studio, authors will be able to decide how their knowledge is presented,
arranging text, images, facts and shapes freely and adapting the layout to each
screen size, or simply write in reading order when design is not the point.
Underneath every design is an open, versioned document that keeps content
separate from presentation, so headings, reading order and citations survive any
layout, and readers can always switch to a plain reader view.

Edits are published immediately and kept in an immutable revision history, and
administrative actions are recorded in an audit log. Reading requires no
account, and there is no advertising and no mandatory telemetry. Rhemon's own
web application uses the same public, documented API that is open to everyone
else, and a small installation runs on a single server without depending on
services operated by the project.

## Status

Rhemon is pre-alpha. There are no releases and no public instance yet.

The API already handles accounts, roles, articles with their revisions, private
drafts and image uploads, and the web application reads published articles,
their history and their images from it. Studio is being built and is not part of
the application yet, so articles can currently only be created through the API.
Search, moderation tools and the developer platform for bots and integrations
are still to come. Work in progress happens in
[open pull requests](https://github.com/rhemonproject/rhemon/pulls).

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
