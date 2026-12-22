// SPDX-License-Identifier: AGPL-3.0-only

import {
	getApiJson,
	interpretResult,
	isRecord,
	type ApiOutcome,
	type ApiResult
} from '#lib/api/client.ts';
import { readCursorPage, type CursorPage } from '../cursor-list.svelte.ts';
import { readActor, type IdentityReference } from '../identities/api.ts';
import { readOptionalText } from '../notice/record.ts';
import { isOneOf } from '../reports/types.ts';
import { sendConsoleChange } from '../send-change.ts';

export const INVITATION_STATUSES = [
	'active',
	'pending_verification',
	'redeemed',
	'expired',
	'revoked'
] as const;

export const INVITATION_KINDS = ['personal', 'transferable'] as const;

export type InvitationStatus = (typeof INVITATION_STATUSES)[number];
export type InvitationKind = (typeof INVITATION_KINDS)[number];

export interface Invitation {
	id: string;
	kind: InvitationKind;
	status: InvitationStatus;
	email: string | null;
	note: string | null;
	createdAt: string;
	createdBy: IdentityReference | null;
	expiresAt: string | null;
	redeemedAt: string | null;
	account: IdentityReference | null;
	revokedAt: string | null;
	revokedBy: IdentityReference | null;
	personalDataErasedAt: string | null;
}

export interface CreatedInvitation {
	invitation: Invitation;
	code: string;
	link: string;
}

export interface InvitationFilter {
	status: InvitationStatus | null;
	kind: InvitationKind | null;
}

export interface InvitationDraft {
	email: string | null;
	expiresAt: string | null;
	note: string | null;
}

const INVITATION_PAGE_SIZE = 25;
const REVOCABLE_STATUSES: readonly InvitationStatus[] = [
	'active',
	'pending_verification',
	'expired'
];

export function readInvitation(value: unknown): Invitation | null {
	if (!isRecord(value) || typeof value.id !== 'string') return null;
	if (!isOneOf(INVITATION_KINDS, value.kind) || !isOneOf(INVITATION_STATUSES, value.status)) {
		return null;
	}
	if (typeof value.created_at !== 'string') return null;
	const email = readOptionalText(value.email);
	const note = readOptionalText(value.note);
	const expiresAt = readOptionalText(value.expires_at);
	const redeemedAt = readOptionalText(value.redeemed_at);
	const revokedAt = readOptionalText(value.revoked_at);
	const personalDataErasedAt = readOptionalText(value.personal_data_erased_at);
	const createdBy = readActor(value.created_by);
	const account = readActor(value.account);
	const revokedBy = readActor(value.revoked_by);
	if (
		email === undefined ||
		note === undefined ||
		expiresAt === undefined ||
		redeemedAt === undefined ||
		revokedAt === undefined ||
		personalDataErasedAt === undefined ||
		createdBy === undefined ||
		account === undefined ||
		revokedBy === undefined
	) {
		return null;
	}
	return {
		id: value.id,
		kind: value.kind,
		status: value.status,
		email,
		note,
		createdAt: value.created_at,
		createdBy,
		expiresAt,
		redeemedAt,
		account,
		revokedAt,
		revokedBy,
		personalDataErasedAt
	};
}

function readInvitationResponse(body: unknown): Invitation | null {
	return isRecord(body) ? readInvitation(body.invitation) : null;
}

function readCreatedInvitation(body: unknown): CreatedInvitation | null {
	if (!isRecord(body)) return null;
	const invitation = readInvitation(body.invitation);
	const { code, link } = body;
	if (invitation === null || typeof code !== 'string' || typeof link !== 'string') return null;
	return { invitation, code, link };
}

export function isRevocable(invitation: Invitation): boolean {
	return REVOCABLE_STATUSES.includes(invitation.status);
}

export async function loadInvitations(
	filter: InvitationFilter,
	cursor: string | null
): Promise<ApiOutcome<CursorPage<Invitation>>> {
	const query = new URLSearchParams({ limit: String(INVITATION_PAGE_SIZE) });
	if (filter.status) query.set('status', filter.status);
	if (filter.kind) query.set('kind', filter.kind);
	if (cursor !== null) query.set('cursor', cursor);
	return interpretResult(
		await getApiJson(`/api/v1/instance/invitations?${query.toString()}`),
		(body) => readCursorPage(body, 'invitations', readInvitation)
	);
}

export async function createInvitation(
	draft: InvitationDraft
): Promise<ApiOutcome<CreatedInvitation>> {
	return interpretResult(
		await sendConsoleChange('POST', '/api/v1/instance/invitations', {
			email: draft.email,
			expires_at: draft.expiresAt,
			note: draft.note
		}),
		readCreatedInvitation
	);
}

export async function revokeInvitation(invitationId: string): Promise<ApiOutcome<Invitation>> {
	const result: ApiResult = await sendConsoleChange(
		'POST',
		`/api/v1/instance/invitations/${encodeURIComponent(invitationId)}/revoke`
	);
	return interpretResult(result, readInvitationResponse);
}
