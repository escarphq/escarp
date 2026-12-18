# Architecture notes

Escarp keeps source code free of explanatory comments. This document records
the security invariants, concurrency guarantees and design decisions that the
code relies on but cannot express through names and types alone. Update it in
the same change that alters one of these rules.

## API

### Requests and errors

- `ApiError` separates public and internal information: its `Display` output is
  the message returned to clients, while internal details remain in the error
  source and are only logged.
- Request logs record the path without the query string, because query strings
  may carry sensitive values.
- `DatabaseConfig` deliberately does not implement `Debug`, because the
  database URL may contain credentials.

### Client addresses and rate limits

- `X-Forwarded-For` is only evaluated for requests from configured trusted
  proxies; forwarded headers from any other peer are ignored.
- The forwarded chain is walked from the nearest hop, and the first address
  that is not a trusted proxy is the client address.
- Rate limits group IPv6 clients by their `/64` network, because a single
  subscriber usually controls the whole network.
- When the rate limit table is full and no window has expired, new clients are
  rejected, so memory use stays bounded.

## Accounts

### Passwords and registration

- Passwords are hashed with Argon2id using the parameters recommended by the
  OWASP Password Storage Cheat Sheet: 19 MiB of memory, 2 iterations and a
  parallelism of 1.
- A password is used exactly as entered. It is never trimmed, normalized or
  truncated, and its length is counted in Unicode scalar values.
- Hashing is memory- and CPU-intensive. Requests beyond the hashing capacity
  and queue limit are rejected with `503 service_busy` instead of queueing
  without bound.
- Registration hashes the password before acquiring a database connection, so
  slow hashing never holds a connection.
- Whether an email address already belongs to an account must not change the
  result or timing of a registration. Unverified accounts may share an address;
  only verification enforces uniqueness.

### Usernames and display names

- Separators are ignored when a username is compared with reserved names, so
  names such as `ad.min` cannot imitate them.
- Display names must not consist only of whitespace or invisible characters:
  Hangul choseong filler (U+115F), Hangul jungseong filler (U+1160), zero width
  space (U+200B), zero width non-joiner (U+200C), zero width joiner (U+200D),
  word joiner (U+2060), Braille pattern blank (U+2800), Hangul filler (U+3164),
  zero width no-break space (U+FEFF) and halfwidth Hangul filler (U+FFA0).
- Control characters, line and paragraph separators and bidirectional
  embeddings, overrides and isolates (U+202A to U+202E, U+2066 to U+2069) are
  rejected because they enable text spoofing.

### Email addresses

- Email addresses are personal data and must not appear in logs; their `Debug`
  output is redacted.
- Normalization does not apply provider-specific rules such as removing dots or
  `+tags`, because these rules differ between providers.
- Unverified addresses are not unique. Resolving an account by email address
  must only consider verified addresses.

### Email verification and reclamation

- Only the SHA-256 hash of a verification token is stored. Tokens are
  single-use and bound to one email address of one account, and the secret is
  never logged or returned through the API.
- A token never outlives the reservation of its account.
- Reclaiming an expired registration locks the `users` row and re-checks it
  before deletion. Verification clears the reservation deadline under the same
  lock, so a verified account is never deleted.
- Confirmation locks the account row before consuming the token, in the same
  order as reclamation, so the two are serialized. Reclamation deletes the
  tokens of the removed account, so they can never confirm a later account with
  the same username or address.

## Web application

- `src/app.html` applies the stored theme with an inline script before the
  first paint. The storage key and theme values must match
  `src/lib/styles/theme.ts`.
- The desktop breakpoint (`48rem`) appears in `DESKTOP_QUERY` in
  `MobileNavigation.svelte` and in the media query of `SiteHeader.svelte`; both
  must change together.
- The header omits its search field on the homepage and the search page, which
  already lead with the wordmark or a prominent search field.
- `light-dark()` resolves where a custom property is declared, so every theme
  scope in `tokens.css` redeclares the colors.
- ESLint's `no-undef` rule is disabled because TypeScript already reports
  undefined identifiers.

## Build and tests

- `escarp_api/build.rs` rebuilds the embedded migrations whenever the
  `migrations/` directory changes.
- The development profile compiles `argon2` with optimizations, because
  password hashing is otherwise too slow for tests.
- Integration tests create bot identities with SQL, because bots have no
  creation operation yet.
