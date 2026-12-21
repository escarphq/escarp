// SPDX-License-Identifier: AGPL-3.0-only

import type { ApiFailure } from '#lib/api/client.ts';
import { readTimestamp } from '#lib/api/timestamps.ts';
import { formatZonedDateTime } from '#lib/features/account-settings/format.ts';
import { m } from '#lib/paraglide/messages.js';

const RESTRICTED_CODE = 'account_restricted';

export function describeRestriction(failure: ApiFailure): string | null {
	if (failure.kind !== 'error' || failure.code !== RESTRICTED_CODE) return null;
	const reason = failure.details?.reason;
	const expiresAt = readTimestamp(failure.details?.expires_at);
	const summary = expiresAt
		? m.restriction_failure_until({ date: formatZonedDateTime(expiresAt) })
		: m.restriction_failure();
	return typeof reason === 'string' && reason !== ''
		? `${summary} ${m.restriction_reason({ reason })}`
		: summary;
}
