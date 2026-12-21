// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, describe, expect, it, vi } from 'vitest';
import { ownProfileDocumentApi } from './own-document.ts';

afterEach(() => {
	vi.unstubAllGlobals();
});

describe('loading the own profile document', () => {
	it('reads the licence consent although no document exists yet', async () => {
		const licence = { key: 'CC-BY-SA-4.0', terms_version: '2026-12' };
		const body = {
			profile_document: null,
			licence_consent: { required: true, licence, reason: 'missing' }
		};
		vi.stubGlobal('fetch', vi.fn().mockResolvedValue(Response.json(body)));
		expect(await ownProfileDocumentApi.load()).toEqual({
			ok: true,
			value: {
				document: null,
				licenceConsent: {
					required: true,
					licence: { key: 'CC-BY-SA-4.0', termsVersion: '2026-12' },
					reason: 'missing'
				}
			}
		});
	});
});
