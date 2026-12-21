// SPDX-License-Identifier: AGPL-3.0-only

import type { ApiFailure } from '#lib/api/client.ts';
import { m } from '#lib/paraglide/messages.js';
import { resolveEnd, type EndChoice } from './end-time.ts';

export interface ModerationNotice {
	reason: string;
	internalNote: string | null;
	expiresAt: string | null;
}

export interface NoticeDraft extends EndChoice {
	reason: string;
	internalNote: string;
}

type NoticeField = 'reason' | 'internal_note' | 'expires_at';

export type NoticeErrors = Partial<Record<NoticeField, string>>;

export type NoticeValidation =
	{ ok: true; notice: ModerationNotice } | { ok: false; errors: NoticeErrors };

export const MAX_REASON_LENGTH = 1000;
export const MAX_NOTE_LENGTH = 5000;

const INVALID_REQUEST_STATUS = 400;

const FIELD_ERRORS: Record<NoticeField, () => string> = {
	reason: () => m.console_notice_reason_invalid({ max: MAX_REASON_LENGTH }),
	internal_note: () => m.console_notice_internal_invalid({ max: MAX_NOTE_LENGTH }),
	expires_at: () => m.console_notice_end_past()
};

const NOTICE_FIELDS: readonly NoticeField[] = ['reason', 'internal_note', 'expires_at'];

function countCharacters(text: string): number {
	return Array.from(text).length;
}

export function normalizeNote(note: string): string | null {
	return note.trim() || null;
}

export function describeNoteProblem(note: string): string | undefined {
	return countCharacters(note.trim()) > MAX_NOTE_LENGTH ? FIELD_ERRORS.internal_note() : undefined;
}

function describeReasonProblem(reason: string): string | undefined {
	if (reason === '') return m.console_notice_reason_missing();
	return countCharacters(reason) > MAX_REASON_LENGTH ? FIELD_ERRORS.reason() : undefined;
}

export function validateNotice(draft: NoticeDraft, now: Date): NoticeValidation {
	const reason = draft.reason.trim();
	const end = resolveEnd(draft, now);
	const reasonProblem = describeReasonProblem(reason);
	const noteProblem = describeNoteProblem(draft.internalNote);
	if (reasonProblem || noteProblem || !end.ok) {
		return {
			ok: false,
			errors: {
				reason: reasonProblem,
				internal_note: noteProblem,
				expires_at: end.ok
					? undefined
					: end.problem === 'missing'
						? m.console_notice_end_missing()
						: m.console_notice_end_past()
			}
		};
	}
	return {
		ok: true,
		notice: {
			reason,
			internalNote: normalizeNote(draft.internalNote),
			expiresAt: end.expiresAt
		}
	};
}

export function readRejectedField(failure: ApiFailure): NoticeErrors | null {
	if (failure.kind !== 'error' || failure.status !== INVALID_REQUEST_STATUS) return null;
	const field = NOTICE_FIELDS.find((candidate) => candidate === failure.details?.field);
	return field ? { [field]: FIELD_ERRORS[field]() } : null;
}

export function toNoticePayload({ reason, internalNote, expiresAt }: ModerationNotice) {
	return { reason, internal_note: internalNote, expires_at: expiresAt };
}
