// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import {
	findCaseArticleId,
	findInstanceArticlePath,
	findInstanceProfileUsername,
	isCaseReference,
	readExternalLink
} from './links.ts';
import { readReportCase } from './read.ts';
import { ARTICLE_ID, createCaseBody } from './test-fixtures.ts';

describe('readExternalLink', () => {
	it.each(['https://example.org/a?b=1', 'http://example.org/'])('links %s', (address) => {
		expect(readExternalLink(address)).toBe(new URL(address).href);
	});

	it.each([
		'javascript:alert(1)',
		'data:text/html,x',
		'ftp://example.org',
		'mailto:a@example.org',
		'//example.org',
		'/relative',
		'not an address',
		''
	])('does not link %j', (address) => {
		expect(readExternalLink(address)).toBeNull();
	});
});

describe('findInstanceArticlePath', () => {
	const origin = 'https://rhemon.example';

	it('derives the article path on this instance', () => {
		expect(findInstanceArticlePath('https://rhemon.example/articles/en/topic', origin)).toBe(
			'/articles/en/topic'
		);
		expect(findInstanceArticlePath('https://rhemon.example/articles/topic', origin)).toBe(
			'/articles/topic'
		);
	});

	it('finds the article of a revision address', () => {
		expect(
			findInstanceArticlePath('https://rhemon.example/articles/en/topic/revisions/abc', origin)
		).toBe('/articles/en/topic');
	});

	it('ignores other instances and other pages', () => {
		expect(findInstanceArticlePath('https://other.example/articles/en/topic', origin)).toBeNull();
		expect(findInstanceArticlePath('https://rhemon.example/@ada', origin)).toBeNull();
		expect(findInstanceArticlePath('javascript:alert(1)', origin)).toBeNull();
	});
});

describe('isCaseReference', () => {
	it('accepts the contract format only', () => {
		expect(isCaseReference('2026-000042')).toBe(true);
		expect(isCaseReference('2026-42')).toBe(false);
		expect(isCaseReference('../2026')).toBe(false);
	});
});

function readCase(overrides: Record<string, unknown>) {
	const reportCase = readReportCase(createCaseBody(overrides));
	if (reportCase === null) throw new Error('fixture');
	return reportCase;
}

describe('findCaseArticleId', () => {
	it('uses the reported article', () => {
		expect(findCaseArticleId(readCase({ target: { type: 'article', id: ARTICLE_ID } }))).toBe(
			ARTICLE_ID
		);
	});

	it('uses the only affected article of a reported revision', () => {
		const revision = { type: 'revision', id: '0198f2d0-0000-7000-8000-000000000099' };
		expect(
			findCaseArticleId(readCase({ target: revision, affected: { articles: [ARTICLE_ID] } }))
		).toBe(ARTICLE_ID);
		expect(findCaseArticleId(readCase({ target: revision }))).toBeNull();
		expect(
			findCaseArticleId(
				readCase({ target: revision, affected: { articles: [ARTICLE_ID, revision.id] } })
			)
		).toBeNull();
	});

	it('knows no article for other targets', () => {
		expect(findCaseArticleId(readCase({ target: { type: 'media', id: ARTICLE_ID } }))).toBeNull();
		expect(findCaseArticleId(readCase({}))).toBeNull();
	});
});

describe('findInstanceProfileUsername', () => {
	const origin = 'https://rhemon.example';

	it('reads the username of a profile address on this instance', () => {
		expect(findInstanceProfileUsername('https://rhemon.example/@ada', origin)).toBe('ada');
		expect(findInstanceProfileUsername('https://rhemon.example/@ada?x=1#top', origin)).toBe('ada');
	});

	it.each([
		'https://other.example/@ada',
		'https://rhemon.example/@ada/contributions',
		'https://rhemon.example/articles/en/ada',
		'https://rhemon.example/@%E0%A4%A',
		'javascript:alert(1)'
	])('knows no username in %s', (address) => {
		expect(findInstanceProfileUsername(address, origin)).toBeNull();
	});
});
