# Architecture notes

Escarp keeps source code free of explanatory comments. This document records
the security invariants, concurrency guarantees and design decisions that the
code relies on but cannot express through names and types alone. Update it in
the same change that alters one of these rules.

## Accounts

### Email verification links

- The token travels in the URL fragment, which browsers never send to a server.
  Opening the link only shows a page; confirming takes a deliberate `POST`, so
  link scanners cannot consume tokens.
- Issuing a new token leaves earlier tokens valid. Tokens are removed when they
  are used, when the address is verified, when the registration is removed, or
  once they expire.

### Verification email requests

- Registration and resend responses never depend on whether a matching pending
  registration exists or whether delivery limits suppress the email.
- Resend requests are answered before the lookup happens. Each instance keeps
  the lookups in one bounded in-memory queue processed by a single worker. A
  full queue is a global condition and is answered with `503 service_busy`.
- Matching requests are stored in the `email_verification_outbox` table.
  Registration writes the row in the same transaction as the account, so
  requests survive restarts and any instance can deliver them. One row per
  account collapses repeated requests into one delivery.

### Verification email delivery

- Delivery is at least once. A worker claims a row with a lease that hides it
  from other workers; a worker that stops between sending and completing the
  row leaves it to be retried once the lease expires.
- Completing or rescheduling a row requires the attempt number of the claim,
  so a worker whose lease expired cannot touch a row that another worker has
  claimed since.
- The lease (5 minutes) must exceed one delivery attempt. The SMTP transport's
  own timeout only bounds connecting, so the whole SMTP exchange is limited to
  60 seconds; without that limit an unresponsive server would stall delivery
  indefinitely.
- Transport errors can quote the recipient address or the server reply. Only
  the error kind and the SMTP status code are logged, and neither contains
  addresses, message content, server replies or credentials.
- `MailConfig` deliberately does not implement `Debug`, because the SMTP URL
  may contain credentials.

### Delivery limits

- Every issued token is recorded in `email_verification_deliveries` before it
  is delivered, so failed deliveries and retries count against the limits per
  recipient and per account across all instances.
- Delivery records have no foreign key to the account, so deleting an account
  does not reset its limits. Records are kept for one limit window.
- Recipients are stored as an HMAC-SHA-256 of the normalized address, keyed
  with a server-side secret. A database dump alone does not reveal which
  addresses received verification emails, and known addresses cannot be
  confirmed by hashing them. All instances must use the same key; a new key
  starts the per-recipient limits afresh.

### Locking

- Token issuance shares the `users` row lock with verification and
  reclamation, so an account cannot be verified or deleted while a token is
  issued for it.
- After the row lock, issuance takes a transaction-scoped advisory lock derived
  from the recipient hash. It serializes deliveries to one recipient across all
  accounts and instances; nothing else takes this lock.
- Resend requests take the `users` row lock before writing to the outbox, so a
  registration that is being verified or deleted is either queued before or
  not at all.

### Registration cleanup

- Each cleanup batch is a separate statement, so cleanup never holds locks for
  long.
- Rows locked by a concurrent verification, reclamation or token issuance are
  skipped; a later run removes them if they are still expired.
- Delivery records are kept for the limit window because the delivery limits
  count them.

## Build and tests

- The email verification API tests rely on resend lookups and deliveries each
  running in order on a single worker: once an expected message arrives,
  earlier requests have been handled.
