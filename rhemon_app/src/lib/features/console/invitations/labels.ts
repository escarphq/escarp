// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';
import type { InvitationKind, InvitationStatus } from './api.ts';

const STATUS_LABELS: Record<InvitationStatus, () => string> = {
	active: m.console_invitations_status_active,
	pending_verification: m.console_invitations_status_pending_verification,
	redeemed: m.console_invitations_status_redeemed,
	expired: m.console_invitations_status_expired,
	revoked: m.console_invitations_status_revoked
};

const KIND_LABELS: Record<InvitationKind, () => string> = {
	personal: m.console_invitations_kind_personal,
	transferable: m.console_invitations_kind_transferable
};

export function describeInvitationStatus(status: InvitationStatus): string {
	return STATUS_LABELS[status]();
}

export function describeInvitationKind(kind: InvitationKind): string {
	return KIND_LABELS[kind]();
}
