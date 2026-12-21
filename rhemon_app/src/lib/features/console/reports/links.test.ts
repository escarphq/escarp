// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { findInstanceArticlePath, isCaseReference, readExternalLink } from './links.ts';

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
