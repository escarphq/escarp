// SPDX-License-Identifier: AGPL-3.0-only

import {
	getApiJson,
	interpretResult,
	isRecord,
	type ApiFailure,
	type ApiOutcome
} from '#lib/api/client.ts';
import { m } from '#lib/paraglide/messages.js';

export const LICENCE_CONSENT_REQUIRED = 'licence_consent_required';

export type LicenceConsentVariant = 'article' | 'translation' | 'profile';

export type LicenceConsentReason = 'missing' | 'terms_changed';

export interface Licence {
	key: string;
	termsVersion: string;
}

export interface LicenceConsentState {
	required: boolean;
	licence: Licence;
	reason: LicenceConsentReason | null;
}

export interface LicenceTerms {
	name: string;
	shortName: string;
	url?: string;
}

const CC_BY_SA_4_0 = 'CC-BY-SA-4.0';

export function describeLicenceTerms(licence: Licence): LicenceTerms {
	if (licence.key === CC_BY_SA_4_0) {
		return {
			name: m.licence_name_cc_by_sa_4_0(),
			shortName: 'CC BY-SA 4.0',
			url: 'https://creativecommons.org/licenses/by-sa/4.0/'
		};
	}
	return { name: licence.key, shortName: licence.key };
}

export function readLicence(value: unknown): Licence | null {
	if (!isRecord(value)) return null;
	const { key, terms_version: termsVersion } = value;
	if (typeof key !== 'string' || key === '') return null;
	if (typeof termsVersion !== 'string' || termsVersion === '') return null;
	return { key, termsVersion };
}

export function readLicenceConsentState(value: unknown): LicenceConsentState | null {
	if (!isRecord(value) || typeof value.required !== 'boolean') return null;
	const licence = readLicence(value.licence);
	if (licence === null) return null;
	if (!value.required) return { required: false, licence, reason: null };
	return { required: true, licence, reason: readReason(value.reason) };
}

export function readRequiredConsent(failure: ApiFailure): LicenceConsentState | null {
	if (failure.kind !== 'error' || failure.code !== LICENCE_CONSENT_REQUIRED) return null;
	const licence = readLicence(failure.details?.licence);
	if (licence === null) return null;
	return { required: true, licence, reason: readReason(failure.details?.reason) };
}

export function toLicencePayload(licence: Licence): { key: string; terms_version: string } {
	return { key: licence.key, terms_version: licence.termsVersion };
}

export async function loadLicenceConsent(
	article: string,
	signal?: AbortSignal
): Promise<ApiOutcome<LicenceConsentState>> {
	const result = await getApiJson(
		`/api/v1/articles/${encodeURIComponent(article)}/licence-consent`,
		signal
	);
	return interpretResult(result, readLicenceConsentState);
}

function readReason(value: unknown): LicenceConsentReason {
	return value === 'terms_changed' ? 'terms_changed' : 'missing';
}
