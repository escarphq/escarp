// SPDX-License-Identifier: AGPL-3.0-only

import type { ApiFailure } from '#lib/api/client.ts';
import { describeSettingsFailure } from '#lib/features/account-settings/failures.ts';
import { m } from '#lib/paraglide/messages.js';

export type InvitationField = 'email' | 'expires_at' | 'note';

export interface InvitationFailure {
	message: string;
	field: InvitationField | null;
}

const NOT_FOUND_STATUS = 404;

function readRejectedField(failure: ApiFailure): InvitationField | null {
	if (failure.kind !== 'error') return null;
	if (failure.code === 'invalid_email') return 'email';
	if (failure.code !== 'invalid_invitation') return null;
	const field = failure.details?.field;
	return field === 'expires_at' || field === 'note' ? field : null;
}

const FIELD_MESSAGES: Record<InvitationField, () => string> = {
	email: m.console_invitations_email_invalid,
	expires_at: m.console_invitations_expiry_invalid,
	note: m.console_invitations_note_invalid
};

export function describeInvitationFailure(failure: ApiFailure): InvitationFailure {
	const field = readRejectedField(failure);
	if (field) return { message: FIELD_MESSAGES[field](), field };
	if (failure.kind === 'error') {
		switch (failure.code) {
			case 'permission_denied':
				return { message: m.console_invitations_denied(), field: null };
			case 'invitation_redeemed':
				return { message: m.console_invitations_revoke_redeemed(), field: null };
			case 'invitation_revoked':
				return { message: m.console_invitations_revoke_revoked(), field: null };
		}
		if (failure.status === NOT_FOUND_STATUS) {
			return { message: m.console_invitations_not_found(), field: null };
		}
	}
	return { message: describeSettingsFailure(failure), field: null };
}
