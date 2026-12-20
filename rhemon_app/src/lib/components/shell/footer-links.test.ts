// SPDX-License-Identifier: AGPL-3.0-only

import { beforeEach, describe, expect, it, vi } from 'vitest';

const TERMS = 'https://wiki.example/terms';
const PRIVACY = 'https://wiki.example/privacy';
const LEGAL_NOTICE = 'https://wiki.example/legal-notice';

interface Pages {
	RHEMON_TERMS_URL?: string;
	RHEMON_PRIVACY_URL?: string;
	RHEMON_LEGAL_NOTICE_URL?: string;
}

async function readLegalLinks(pages: Pages) {
	vi.doMock('$app/env/public', () => ({
		RHEMON_TERMS_URL: undefined,
		RHEMON_PRIVACY_URL: undefined,
		RHEMON_LEGAL_NOTICE_URL: undefined,
		...pages
	}));
	const { listLegalLinks } = await import('./footer-links.ts');
	return listLegalLinks().map(({ label, href }) => [label(), href]);
}

beforeEach(() => vi.resetModules());

describe('listLegalLinks', () => {
	it('is empty without configured pages', async () => {
		expect(await readLegalLinks({})).toEqual([]);
	});

	it('lists every configured page', async () => {
		const links = await readLegalLinks({
			RHEMON_TERMS_URL: TERMS,
			RHEMON_PRIVACY_URL: PRIVACY,
			RHEMON_LEGAL_NOTICE_URL: LEGAL_NOTICE
		});

		expect(links).toEqual([
			['Terms of service', TERMS],
			['Privacy policy', PRIVACY],
			['Legal notice', LEGAL_NOTICE]
		]);
	});

	it.each([
		[{ RHEMON_TERMS_URL: TERMS }, [['Terms of service', TERMS]]],
		[{ RHEMON_PRIVACY_URL: PRIVACY }, [['Privacy policy', PRIVACY]]],
		[{ RHEMON_LEGAL_NOTICE_URL: LEGAL_NOTICE }, [['Legal notice', LEGAL_NOTICE]]]
	])('shows a single page on its own: %j', async (pages, links) => {
		expect(await readLegalLinks(pages)).toEqual(links);
	});
});
