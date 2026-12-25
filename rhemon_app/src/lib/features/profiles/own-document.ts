// SPDX-License-Identifier: AGPL-3.0-only

import {
	getApiJson,
	interpretResult,
	isRecord,
	sendApiJson,
	type ApiFailure,
	type ApiOutcome,
	type ApiResult
} from '#lib/api/client.ts';
import { readDocument, readRedactionGeneration } from '#lib/features/articles/api.ts';
import { CSRF_TOKEN_HEADER } from '#lib/features/auth/api.ts';
import {
	readLicenceConsentState,
	type LicenceConsentState
} from '#lib/features/articles/licence.ts';
import type { ArticleDocument } from '#lib/features/documents/types.ts';

export type ProfileDocumentVisibility = 'public' | 'private';

export interface OwnProfileDocument {
	revisionId: string;
	publishedAt: string;
	language: string;
	visibility: ProfileDocumentVisibility;
	document: ArticleDocument;
	redactionGeneration: number;
}

export interface OwnProfileDocumentLoad {
	document: OwnProfileDocument | null;
	licenceConsent: LicenceConsentState | null;
}

export type ProfileDocumentChange = { ok: true } | { ok: false; failure: ApiFailure };

export interface OwnProfileDocumentApi {
	load: () => Promise<ApiOutcome<OwnProfileDocumentLoad>>;
	setVisibility: (
		csrfToken: string,
		visibility: ProfileDocumentVisibility
	) => Promise<ProfileDocumentChange>;
	delete: (csrfToken: string, revisionId: string) => Promise<ProfileDocumentChange>;
}

const DOCUMENT_PATH = '/api/v1/account/profile/document';
const REQUEST_TIMEOUT_MS = 30_000;

function limitDuration(): AbortSignal {
	return AbortSignal.timeout(REQUEST_TIMEOUT_MS);
}

export function readOwnProfileDocument(body: unknown): OwnProfileDocument | null {
	if (!isRecord(body) || !isRecord(body.profile_document)) return null;
	const { revision_id: revisionId, published_at: publishedAt } = body.profile_document;
	const { language, visibility } = body.profile_document;
	const document = readDocument(body.profile_document.document);
	if (typeof revisionId !== 'string' || typeof publishedAt !== 'string') return null;
	if (typeof language !== 'string' || document === null) return null;
	if (visibility !== 'public' && visibility !== 'private') return null;
	const redactionGeneration = readRedactionGeneration(body.profile_document.redaction_generation);
	return { revisionId, publishedAt, language, visibility, document, redactionGeneration };
}

function readOwnProfileDocumentLoad(body: unknown): OwnProfileDocumentLoad | null {
	if (!isRecord(body)) return null;
	const licenceConsent = readLicenceConsentState(body.licence_consent);
	if (body.profile_document === null) return { document: null, licenceConsent };
	const document = readOwnProfileDocument(body);
	return document && { document, licenceConsent };
}

function confirmChange(result: ApiResult): ProfileDocumentChange {
	return result.ok ? { ok: true } : result;
}

export const ownProfileDocumentApi: OwnProfileDocumentApi = {
	async load() {
		const result = await getApiJson(DOCUMENT_PATH, limitDuration());
		return interpretResult(result, readOwnProfileDocumentLoad);
	},

	async setVisibility(csrfToken, visibility) {
		return confirmChange(
			await sendApiJson(
				'PUT',
				`${DOCUMENT_PATH}/visibility`,
				{ visibility },
				{ [CSRF_TOKEN_HEADER]: csrfToken },
				limitDuration()
			)
		);
	},

	async delete(csrfToken, revisionId) {
		return confirmChange(
			await sendApiJson(
				'DELETE',
				`${DOCUMENT_PATH}?revision_id=${encodeURIComponent(revisionId)}`,
				undefined,
				{ [CSRF_TOKEN_HEADER]: csrfToken },
				limitDuration()
			)
		);
	}
};
