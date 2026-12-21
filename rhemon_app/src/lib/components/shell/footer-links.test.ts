// SPDX-License-Identifier: AGPL-3.0-only

import { beforeEach, describe, expect, it, vi } from 'vitest';
import { listFooterGroups, listLegalLinks } from './footer-links.ts';

const TERMS = 'https://wiki.example/terms';
const PRIVACY = 'https://wiki.example/privacy';
const LEGAL_NOTICE = 'https://wiki.example/legal-notice';

interface Pages {
	RHEMON_TERMS_URL?: string;
	RHEMON_PRIVACY_URL?: string;
	RHEMON_LEGAL_NOTICE_URL?: string;
}

const configured = vi.hoisted((): Pages => ({}));

vi.mock('$app/env/public', () => configured);

function readLegalLinks(pages: Pages) {
	Object.assign(configured, pages);
	return listLegalLinks().map(({ label, href }) => [label(), href]);
}

beforeEach(() => {
	configured.RHEMON_TERMS_URL = undefined;
	configured.RHEMON_PRIVACY_URL = undefined;
	configured.RHEMON_LEGAL_NOTICE_URL = undefined;
});

describe('listLegalLinks', () => {
	it('is empty without configured pages', () => {
		expect(readLegalLinks({})).toEqual([]);
	});

	it('lists every configured page', () => {
		const links = readLegalLinks({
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
	])('shows a single page on its own: %j', (pages, links) => {
		expect(readLegalLinks(pages)).toEqual(links);
	});
});

describe('listFooterGroups', () => {
	it('links to the report page among the policies', () => {
		const policies = listFooterGroups().find(({ title }) => title() === 'Policies');

		const report = policies?.links.find(({ label }) => label() === 'Report content');

		expect(report).toMatchObject({ external: false, href: '/report' });
	});
});
