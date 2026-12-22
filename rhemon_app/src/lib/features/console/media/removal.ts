// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';
import { isCaseReference } from '../redactions/request.ts';
import { isOneOf } from '../reports/types.ts';
import { MEDIA_REMOVAL_REASONS, type MediaRemoval, type MediaRemovalReason } from './api.ts';

export interface RemovalDraft {
	reason: MediaRemovalReason | '';
	caseReference: string;
}

export type RemovalRead =
	| { ok: true; removal: MediaRemoval }
	| { ok: false; errors: { reason?: string; caseReference?: string } };

export function readMediaRemoval(draft: RemovalDraft): RemovalRead {
	const caseReference = draft.caseReference.trim();
	const reasonError = isOneOf(MEDIA_REMOVAL_REASONS, draft.reason)
		? undefined
		: m.console_media_remove_reason_missing();
	const caseError =
		caseReference === '' || isCaseReference(caseReference)
			? undefined
			: m.console_redaction_case_invalid();
	if (reasonError || caseError || draft.reason === '') {
		return { ok: false, errors: { reason: reasonError, caseReference: caseError } };
	}
	return { ok: true, removal: { reason: draft.reason, caseReference: caseReference || null } };
}
