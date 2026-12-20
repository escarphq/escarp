// SPDX-License-Identifier: AGPL-3.0-only

import type { ApiFailure } from '#lib/api/client.ts';
import { describeRetryDelay } from '#lib/features/auth/failures.ts';
import type { ArticleDocument, NodeId } from '#lib/features/documents/types.ts';
import type { DraftDiagnostic } from '#lib/features/drafts/api.ts';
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

const PAUSES: Readonly<Record<SyncPause['kind'], PauseDescription>> = {
	'signed-out': {
		label: 'Not signed in',
		detail: 'Sign in to save your changes as a draft.'
	},
	'other-account': {
		label: 'Other account',
		detail:
			'You are signed in with a different account. Sign in with the account that started these changes to save them.'
	},
	elsewhere: {
		label: 'Open elsewhere',
		detail: 'This draft is being edited in another tab. Nothing is saved from this tab.'
	},
	conflict: {
		label: 'Conflict',
		detail: 'The draft was changed elsewhere. Saving is paused until you choose a version.'
	},
	'local-copy': {
		label: 'Older changes found',
		detail: 'This browser holds older unsaved changes. Saving is paused until you choose a version.'
	},
	published: {
		label: 'Already published',
		detail: 'This draft was published elsewhere. Your later changes are not saved to Rhemon.'
	},
	missing: {
		label: 'Draft deleted',
		detail: 'The saved draft no longer exists. Your changes are not saved to Rhemon.'
	},
	unsupported: {
		label: 'Unsupported format',
		detail:
			'This Rhemon server cannot read the format of the document. Nothing is saved or overwritten.'
	}
};

const DOCUMENT_PROBLEMS: Readonly<Record<string, string>> = {
	invalid_text: 'A heading is empty or text is not valid.',
	invalid_figure: 'An image has no alternative text.',
	unknown_source: 'A citation refers to a source that does not exist.',
	invalid_node: 'A list of facts has no entries or an element is incomplete.',
	invalid_title: 'The title is empty or longer than 300 characters.',
	heading_required: 'A section has no heading.',
	misplaced_heading: 'A heading is not at the start of its section.',
	section_too_deep: 'Sections are nested too deeply.',
	tree_too_deep: 'Elements are nested too deeply.',
	invalid_frame: 'An element has an invalid position or size.',
	missing_frame: 'An element has no position on a canvas.',
	frame_without_layout: 'An element has a position for a canvas that does not exist.',
	invalid_layout: 'A canvas or group has an invalid layout.',
	canvas_too_tall: 'A canvas is taller than Rhemon allows. Move or remove its lowest elements.',
	invalid_link: 'A link address is not allowed.',
	invalid_citation: 'A citation is not valid.',
	invalid_source: 'A source is not valid.',
	invalid_path: 'A drawing is not valid.',
	limit_exceeded: 'The document is larger than Rhemon allows.',
	unknown_content:
		'The document contains an element that this server does not know. It was kept, but it cannot be published.',
	unavailable_media: 'An image was removed, does not exist or is not available to you.',
	media_not_ready: 'An image is still being processed.',
	media_not_released: 'An image has not been released for publication yet.'
};

const FAILURES: Readonly<Record<string, string>> = {
	invalid_slug: 'This address cannot be used.',
	slug_required: 'Enter an address for the article.',
	language_required: 'Choose the language the article is written in.',
	invalid_reason: 'Use 1 to 200 visible characters on a single line for the reason.',
	unauthenticated: 'You are signed out. Sign in and try again.',
	revision_conflict: 'The published page has changed in the meantime. Check it and try again.',
	invalid_language: 'This language is not supported.',
	slug_taken: 'Another article in this language uses this address or used it before.',
	translation_exists: 'The article already has a version in this language.',
	invalid_translation_source: 'The original version of this translation could not be found.',
	invalid_summary: 'Use at most 500 characters on a single line for the summary.',
	invalid_base_revision: 'The revision this draft is based on does not belong to the article.',
	account_changed: 'You are signed in with a different account now.'
};

const PAYLOAD_TOO_LARGE = 413;

export function describePause(pause: SyncPause): PauseDescription {
	return PAUSES[pause.kind];
}

function describeQuota(failure: ApiFailure): string {
	const details = failure.kind === 'error' ? failure.details : undefined;
	const { drafts, draft_limit: limit } = details ?? {};
	return typeof drafts === 'number' && typeof limit === 'number' && drafts >= limit
		? `You have reached the limit of ${limit} drafts.`
		: 'Your drafts use all of the space available to your account.';
}

export function isDocumentProblem(failure: ApiFailure): boolean {
	return failure.kind === 'error' && Object.hasOwn(DOCUMENT_PROBLEMS, failure.code);
}

export function describeFailure(failure: ApiFailure): string {
	if (failure.kind === 'unreachable') return describeUnreachable();
	const connectionProblem = describeConnectionProblem(failure);
	const { code, status, retryAfterSeconds } = failure;
	if (code === 'service_busy') {
		return 'Rhemon is handling a lot of requests right now. Try again in a moment.';
	}
	if (connectionProblem) return connectionProblem;
	if (code === 'rate_limited') {
		return `You reached a limit for saving or publishing. Try again ${describeRetryDelay(retryAfterSeconds)}.`;
	}
	if (code === 'draft_quota_exceeded') return describeQuota(failure);
	if (status === PAYLOAD_TOO_LARGE) return 'The document is too large to be saved.';
	return (
		FAILURES[code] ??
		DOCUMENT_PROBLEMS[code] ??
		`Rhemon did not accept the document (${code.replaceAll('_', ' ')}).`
	);
}

export function describeAddressChangeFailure(failure: ApiFailure): string {
	if (failure.kind === 'unreachable') return describeFailure(failure);
	const delay = describeRetryDelay(failure.retryAfterSeconds);
	switch (failure.code) {
		case 'rate_limited':
			return `You changed the language or address of articles too often. Try again ${delay}.`;
		case 'article_address_limit':
			return `This article was given too many new addresses recently. Try again ${delay}, or return to one of its earlier addresses.`;
		default:
			return describeFailure(failure);
	}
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
		message: DOCUMENT_PROBLEMS[code] ?? `The document is not valid (${code.replaceAll('_', ' ')}).`,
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
