// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import type { LicenceConsentState } from '#lib/features/articles/licence.ts';
import { FakeDraftServer, FakeLeases, FakeLocalDrafts } from './fake-services.ts';
import { createNewDocument } from './new-document.ts';
import { openDocument } from './open-document.ts';

const consent: LicenceConsentState = {
	required: true,
	licence: { key: 'CC-BY-SA-4.0', termsVersion: '2026-12' },
	reason: 'missing'
};

describe('opening the profile page', () => {
	it('hands the consent of the own document to the sync without a draft', async () => {
		const server = new FakeDraftServer();
		server.licenceConsent = consent;
		const result = await openDocument(
			{ kind: 'profile' },
			{
				api: server,
				profileDocuments: server.profileDocuments,
				local: new FakeLocalDrafts(),
				lease: new FakeLeases().open(),
				writer: 'writer',
				createDocument: (type) => createNewDocument(() => crypto.randomUUID(), type)
			},
			false
		);
		if (result.kind !== 'ready') throw new Error(`Opening ended with ${result.kind}`);
		expect(result.opening.start.draft).toBeNull();
		expect(result.opening.start.licenceConsent).toEqual(consent);
	});
});
