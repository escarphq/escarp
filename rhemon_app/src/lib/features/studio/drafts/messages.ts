// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';
import type { ApiFailure } from '#lib/api/client.ts';
import { describeRetryDelay } from '#lib/features/auth/failures.ts';
import type { ArticleDocument, NodeId } from '#lib/features/documents/types.ts';
import type { DraftDiagnostic } from '#lib/features/drafts/api.ts';
import { describeProtection } from '#lib/features/protection/failures.ts';
import { describeRestriction } from '#lib/features/restrictions/failures.ts';
import { describeConnectionProblem, describeUnreachable } from '../connection-messages.ts';
import type { SyncPause } from './draft-sync.svelte.ts';
import { readDetail } from './failures.ts';

export interface PauseDescription {
	label: string;
	detail: string;
}

export interface DocumentProblem {
	message: string;
	nodeId: NodeId | undefined;
}

const PAUSES: Readonly<Record<Exclude<SyncPause['kind'], 'redacted'>, () => PauseDescription>> = {
	'signed-out': () => ({
		label: m.studio_sync_paused_signed_out_label(),
		detail: m.studio_sync_paused_signed_out_detail()
	}),
	'other-account': () => ({
		label: m.studio_sync_paused_other_account_label(),
		detail: m.studio_sync_paused_other_account_detail()
	}),
	elsewhere: () => ({
		label: m.studio_sync_paused_elsewhere_label(),
		detail: m.studio_sync_paused_elsewhere_detail()
	}),
	conflict: () => ({
		label: m.studio_sync_paused_conflict_label(),
		detail: m.studio_sync_paused_conflict_detail()
	}),
	'local-copy': () => ({
		label: m.studio_sync_paused_local_copy_label(),
		detail: m.studio_sync_paused_local_copy_detail()
	}),
	published: () => ({
		label: m.studio_sync_paused_published_label(),
		detail: m.studio_sync_paused_published_detail()
	}),
	missing: () => ({
		label: m.studio_sync_paused_missing_label(),
		detail: m.studio_sync_paused_missing_detail()
	}),
	unsupported: () => ({
		label: m.studio_sync_paused_unsupported_label(),
		detail: m.studio_sync_paused_unsupported_detail()
	})
};

const DOCUMENT_PROBLEMS: Readonly<Record<string, () => string>> = {
	invalid_text: m.studio_document_problem_invalid_text,
	invalid_figure: m.studio_document_problem_invalid_figure,
	unknown_source: m.studio_document_problem_unknown_source,
	invalid_node: m.studio_document_problem_invalid_node,
	invalid_title: m.studio_document_problem_invalid_title,
	heading_required: m.studio_document_problem_heading_required,
	misplaced_heading: m.studio_document_problem_misplaced_heading,
	section_too_deep: m.studio_document_problem_section_too_deep,
	tree_too_deep: m.studio_document_problem_tree_too_deep,
	invalid_frame: m.studio_document_problem_invalid_frame,
	missing_frame: m.studio_document_problem_missing_frame,
	frame_without_layout: m.studio_document_problem_frame_without_layout,
	invalid_layout: m.studio_document_problem_invalid_layout,
	canvas_too_tall: m.studio_document_problem_canvas_too_tall,
	invalid_link: m.studio_document_problem_invalid_link,
	invalid_citation: m.studio_document_problem_invalid_citation,
	invalid_source: m.studio_document_problem_invalid_source,
	invalid_path: m.studio_document_problem_invalid_path,
	invalid_style: m.studio_document_problem_invalid_style,
	invalid_table: m.studio_document_problem_invalid_table,
	invalid_chart: m.studio_document_problem_invalid_chart,
	invalid_formula: m.studio_document_problem_invalid_formula,
	invalid_connector: m.studio_document_problem_invalid_connector,
	limit_exceeded: m.studio_document_problem_limit_exceeded,
	unknown_content: m.studio_document_problem_unknown_content,
	unavailable_media: m.studio_document_problem_unavailable_media,
	media_not_ready: m.studio_document_problem_media_not_ready,
	media_not_released: m.studio_document_problem_media_not_released
};

const FAILURES: Readonly<Record<string, () => string>> = {
	invalid_redaction_marker: m.studio_failure_invalid_redaction_marker,
	redacted_title: m.studio_failure_redacted_title,
	invalid_slug: m.studio_failure_invalid_slug,
	slug_required: m.studio_failure_slug_required,
	language_required: m.studio_failure_language_required,
	invalid_reason: m.studio_failure_invalid_reason,
	unauthenticated: m.studio_failure_unauthenticated,
	revision_conflict: m.studio_failure_revision_conflict,
	invalid_language: m.studio_failure_invalid_language,
	invalid_text_kind: m.studio_failure_invalid_text_kind,
	slug_taken: m.studio_failure_slug_taken,
	translation_exists: m.studio_failure_translation_exists,
	invalid_translation_source: m.studio_failure_invalid_translation_source,
	invalid_summary: m.studio_failure_invalid_summary,
	invalid_base_revision: m.studio_failure_invalid_base_revision,
	account_changed: m.studio_failure_account_changed
};

const PAYLOAD_TOO_LARGE = 413;

export function describePause(pause: SyncPause): PauseDescription {
	if (pause.kind === 'redacted') {
		return pause.final
			? {
					label: m.studio_sync_paused_redacted_label(),
					detail: m.studio_sync_paused_redacted_final_detail()
				}
			: {
					label: m.studio_sync_paused_redacted_label(),
					detail: m.studio_sync_paused_redacted_detail()
				};
	}
	return PAUSES[pause.kind]();
}

function describeQuota(failure: ApiFailure): string {
	const details = failure.kind === 'error' ? failure.details : undefined;
	const { drafts, draft_limit: limit } = details ?? {};
	return typeof drafts === 'number' && typeof limit === 'number' && drafts >= limit
		? m.studio_failure_quota_drafts({ limit })
		: m.studio_failure_quota_space();
}

export function isDocumentProblem(failure: ApiFailure): boolean {
	return failure.kind === 'error' && Object.hasOwn(DOCUMENT_PROBLEMS, failure.code);
}

export function describeFailure(failure: ApiFailure): string {
	if (failure.kind === 'unreachable') return describeUnreachable();
	const connectionProblem = describeConnectionProblem(failure);
	const { code, status, retryAfterSeconds } = failure;
	const denial = describeRestriction(failure) ?? describeProtection(failure);
	if (denial) return denial;
	if (code === 'service_busy') {
		return m.studio_failure_service_busy();
	}
	if (code === 'too_many_concurrent_requests') {
		return m.studio_failure_too_many_concurrent_requests();
	}
	if (connectionProblem) return connectionProblem;
	if (code === 'rate_limited') {
		return m.studio_failure_rate_limited({ delay: describeRetryDelay(retryAfterSeconds) });
	}
	if (code === 'draft_quota_exceeded') return describeQuota(failure);
	if (status === PAYLOAD_TOO_LARGE) return m.studio_failure_too_large();
	return (
		(FAILURES[code] ?? DOCUMENT_PROBLEMS[code])?.() ??
		m.studio_failure_not_accepted({ code: code.replaceAll('_', ' ') })
	);
}

export function describeAddressChangeFailure(failure: ApiFailure): string {
	if (failure.kind === 'unreachable') return describeFailure(failure);
	const delay = describeRetryDelay(failure.retryAfterSeconds);
	switch (failure.code) {
		case 'rate_limited':
			return m.studio_failure_address_rate_limited({ delay });
		case 'article_address_limit':
			return m.studio_failure_address_limit({ delay });
		default:
			return describeFailure(failure);
	}
}

export function describeTextKindChangeFailure(failure: ApiFailure): string {
	if (failure.kind === 'error' && failure.code === 'rate_limited') {
		return m.studio_failure_text_kind_rate_limited({
			delay: describeRetryDelay(failure.retryAfterSeconds)
		});
	}
	return describeFailure(failure);
}

export function locateNode(document: ArticleDocument, location: string): NodeId | undefined {
	if (Object.hasOwn(document.nodes, location)) return location;
	const quoted = JSON.stringify(location);
	return Object.keys(document.nodes).find(
		(id) =>
			document.nodes[id].children === undefined &&
			JSON.stringify(document.nodes[id]).includes(quoted)
	);
}

export function describeDiagnostics(
	document: ArticleDocument,
	diagnostics: readonly DraftDiagnostic[]
): DocumentProblem[] {
	return diagnostics.map(({ code, location }) => ({
		message:
			DOCUMENT_PROBLEMS[code]?.() ??
			m.studio_document_problem_other({ code: code.replaceAll('_', ' ') }),
		nodeId: location === null ? undefined : locateNode(document, location)
	}));
}

export function describeRejection(
	document: ArticleDocument,
	failure: ApiFailure
): DocumentProblem | undefined {
	if (!isDocumentProblem(failure)) return undefined;
	const location = readDetail(failure, 'location') ?? readDetail(failure, 'media_id');
	return {
		message: describeFailure(failure),
		nodeId: location === undefined ? undefined : locateNode(document, location)
	};
}
