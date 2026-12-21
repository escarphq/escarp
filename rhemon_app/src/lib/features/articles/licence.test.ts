// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, describe, expect, it, vi } from 'vitest';
import type { ApiFailure } from '#lib/api/client.ts';
import {
	describeLicenceTerms,
	loadLicenceConsent,
	readLicence,
	readLicenceConsentState,
	readRequiredConsent,
	toLicencePayload
} from './licence.ts';

const LICENCE = { key: 'CC-BY-SA-4.0', terms_version: '1' };
const CONFLICT_STATUS = 409;

function createError(code: string, details?: Record<string, unknown>): ApiFailure {
	return { kind: 'error', status: CONFLICT_STATUS, code, retryAfterSeconds: null, details };
}

afterEach(() => vi.unstubAllGlobals());

describe('readLicence', () => {
	it('reads the key and the terms version', () => {
		expect(readLicence(LICENCE)).toEqual({ key: 'CC-BY-SA-4.0', termsVersion: '1' });
	});

	it.each([null, undefined, 'CC-BY-SA-4.0', {}, { key: '', terms_version: '1' }, { key: 'x' }])(
		'rejects %j',
		(value) => {
			expect(readLicence(value)).toBeNull();
		}
	);
});

describe('readLicenceConsentState', () => {
	it('reads a required consent with its reason', () => {
		expect(
			readLicenceConsentState({ required: true, licence: LICENCE, reason: 'terms_changed' })
		).toEqual({
			required: true,
			licence: { key: 'CC-BY-SA-4.0', termsVersion: '1' },
			reason: 'terms_changed'
		});
	});

	it('treats an unknown reason of a required consent as missing', () => {
		expect(
			readLicenceConsentState({ required: true, licence: LICENCE, reason: 'other' })?.reason
		).toBe('missing');
	});

	it('drops the reason of a given consent', () => {
		expect(
			readLicenceConsentState({ required: false, licence: LICENCE, reason: 'missing' })
		).toEqual({
			required: false,
			licence: { key: 'CC-BY-SA-4.0', termsVersion: '1' },
			reason: null
		});
	});

	it.each([null, {}, { required: 'yes', licence: LICENCE }, { required: true, licence: null }])(
		'rejects %j',
		(value) => {
			expect(readLicenceConsentState(value)).toBeNull();
		}
	);
});

describe('readRequiredConsent', () => {
	it('reads the licence and reason from a consent conflict', () => {
		expect(
			readRequiredConsent(
				createError('licence_consent_required', { licence: LICENCE, reason: 'missing' })
			)
		).toEqual({
			required: true,
			licence: { key: 'CC-BY-SA-4.0', termsVersion: '1' },
			reason: 'missing'
		});
	});

	it('ignores other errors and incomplete details', () => {
		expect(readRequiredConsent(createError('revision_conflict'))).toBeNull();
		expect(readRequiredConsent(createError('licence_consent_required'))).toBeNull();
		expect(readRequiredConsent({ kind: 'unreachable' })).toBeNull();
	});
});

describe('licence terms', () => {
	it('names CC BY-SA 4.0 and links to its deed', () => {
		expect(describeLicenceTerms({ key: 'CC-BY-SA-4.0', termsVersion: '1' })).toEqual({
			name: 'Creative Commons Attribution-ShareAlike 4.0',
			shortName: 'CC BY-SA 4.0',
			url: 'https://creativecommons.org/licenses/by-sa/4.0/'
		});
	});

	it('shows an unknown licence by its key without a link', () => {
		expect(describeLicenceTerms({ key: 'other', termsVersion: '2' })).toEqual({
			name: 'other',
			shortName: 'other'
		});
	});

	it('sends the licence in the API shape', () => {
		expect(toLicencePayload({ key: 'CC-BY-SA-4.0', termsVersion: '1' })).toEqual(LICENCE);
	});
});

describe('loadLicenceConsent', () => {
	it('asks the API for the consent of the encoded article without caching', async () => {
		const fetch = vi.fn(() =>
			Promise.resolve(Response.json({ required: true, licence: LICENCE, reason: 'missing' }))
		);
		vi.stubGlobal('fetch', fetch);

		const result = await loadLicenceConsent('en:granite');

		expect(result).toMatchObject({ ok: true, value: { required: true } });
		const [path, init] = fetch.mock.calls[0] as unknown as [string, RequestInit];
		expect(path).toBe('/api/v1/articles/en%3Agranite/licence-consent');
		expect(init.method).toBe('GET');
		expect(init.cache).toBe('no-store');
	});

	it('reports a malformed answer as a failure', async () => {
		vi.stubGlobal(
			'fetch',
			vi.fn(() => Promise.resolve(Response.json({})))
		);

		const result = await loadLicenceConsent('en:granite');

		expect(result.ok).toBe(false);
	});
});
