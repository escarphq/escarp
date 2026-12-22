// SPDX-License-Identifier: AGPL-3.0-only

import {
	interpretResult,
	isRecord,
	loadPublicApiJson,
	postApiJson,
	type ApiFetch,
	type ApiOutcome
} from '#lib/api/client.ts';
import { readAdmitted, type Admission } from './instance.ts';

export type InvitationKind = 'personal' | 'transferable';

export interface InvitationCheck {
	kind: InvitationKind;
	expiresAt: string | null;
}

const INVITATION_KINDS: readonly string[] = ['personal', 'transferable'];

export async function loadAdmission(fetch: ApiFetch): Promise<Admission> {
	const result = await loadPublicApiJson(fetch, '/api/v1/auth/session', undefined, 'no-store');
	if (!result.ok) {
		const { failure } = result;
		return failure.kind === 'error' && failure.status === 401 ? 'signed-out' : 'unavailable';
	}
	const admitted = readAdmitted(result.body);
	if (admitted === null) return 'unavailable';
	return admitted ? 'admitted' : 'waiting';
}

export async function checkInvitation(code: string): Promise<ApiOutcome<InvitationCheck>> {
	return interpretResult(
		await postApiJson('/api/v1/invitations/check', { code }),
		readInvitationCheck
	);
}

function readInvitationCheck(body: unknown): InvitationCheck | null {
	if (!isRecord(body)) return null;
	const { kind, expires_at: expiresAt } = body;
	if (typeof kind !== 'string' || !INVITATION_KINDS.includes(kind)) return null;
	if (expiresAt !== null && typeof expiresAt !== 'string') return null;
	return { kind: kind as InvitationKind, expiresAt };
}
