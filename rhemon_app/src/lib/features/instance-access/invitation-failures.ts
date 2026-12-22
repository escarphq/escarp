// SPDX-License-Identifier: AGPL-3.0-only

import type { ApiFailure } from '#lib/api/client.ts';
import { m } from '#lib/paraglide/messages.js';

const INVITATION_FAILURES: Readonly<Record<string, () => string>> = {
	invitation_invalid: m.invitation_invalid,
	invitation_expired: m.invitation_expired,
	invitation_revoked: m.invitation_revoked,
	invitation_redeemed: m.invitation_redeemed,
	invitation_required: m.invitation_required,
	registration_closed: m.registration_closed
};

export function describeInvitationFailure(failure: ApiFailure): string | null {
	if (failure.kind !== 'error') return null;
	return INVITATION_FAILURES[failure.code]?.() ?? null;
}
