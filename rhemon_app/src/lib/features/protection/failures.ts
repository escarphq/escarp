// SPDX-License-Identifier: AGPL-3.0-only

import type { ApiFailure } from '#lib/api/client.ts';
import { readTimestamp } from '#lib/api/timestamps.ts';
import { formatZonedDateTime } from '#lib/features/account-settings/format.ts';
import { m } from '#lib/paraglide/messages.js';

const PROTECTED_CODE = 'article_protected';

export function describeProtection(failure: ApiFailure): string | null {
	if (failure.kind !== 'error' || failure.code !== PROTECTED_CODE) return null;
	const expiresAt = readTimestamp(failure.details?.expires_at);
	return expiresAt
		? m.protection_failure_until({ date: formatZonedDateTime(expiresAt) })
		: m.protection_failure();
}
