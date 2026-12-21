// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import {
	createArticleReference,
	resolveArticlePath,
	resolveComparisonFormPath,
	resolveComparisonPath,
	resolveDiscussionPath,
	resolveHistoryPath,
	resolveLanguageHistoryPath,
	resolveRevisionPath,
	type ArticleAddress
} from './address.ts';
import { isLanguageSegment } from './language-segment.ts';

const REVISION = '01a28e00-0000-7000-8000-000000000002';
const PARENT_REVISION = '01a28e00-0000-7000-8000-000000000001';

describe('isLanguageSegment', () => {
	it.each(['de', 'DE', 'pt-BR', 'pt-br', 'zh-Hans', 'und'])('accepts %s', (segment) => {
		expect(isLanguageSegment(segment)).toBe(true);
	});

	it.each(['', 'berlin', 'random', 'history', 'de-berlin', 'xx', 'de:berlin'])(
		'rejects %j',
		(segment) => {
			expect(isLanguageSegment(segment)).toBe(false);
		}
	);
});

describe('article addresses', () => {
	it.each<[ArticleAddress, string, string, string]>([
		[{ language: 'de', slug: 'berlin' }, 'de:berlin', '/articles/de/berlin', '/articles/de/berlin'],
		[
			{ language: 'pt-BR', slug: 'berlin' },
			'pt-BR:berlin',
			'/articles/pt-BR/berlin',
			'/articles/pt-BR/berlin'
		],
		[{ slug: 'berlin' }, 'berlin', '/articles/berlin', '/articles/berlin'],
		[{ language: '', slug: 'berlin' }, 'berlin', '/articles/berlin', '/articles/berlin'],
		[{ language: 'und', slug: 'berlin' }, 'berlin', '/articles/berlin', '/articles/berlin'],
		[{ language: '', slug: 'de' }, 'de', '/articles/de', '/articles/und/de'],
		[{ language: 'und', slug: 'pt-br' }, 'pt-br', '/articles/pt-br', '/articles/und/pt-br'],
		[{ slug: 'random' }, 'und:random', '/articles/random', '/articles/random'],
		[{ language: 'und', slug: 'random' }, 'und:random', '/articles/random', '/articles/random'],
		[{ language: 'de', slug: 'random' }, 'de:random', '/articles/de/random', '/articles/de/random'],
		[{ language: 'en', slug: 'de' }, 'en:de', '/articles/en/de', '/articles/en/de'],
		[
			{ language: 'de', slug: 'history' },
			'de:history',
			'/articles/de/history',
			'/articles/de/history'
		]
	])('resolve %j', (address, reference, articlePath, subpageBase) => {
		expect(createArticleReference(address)).toBe(reference);
		expect(resolveArticlePath(address)).toBe(articlePath);
		expect(resolveHistoryPath(address)).toBe(`${subpageBase}/history`);
		expect(resolveHistoryPath(address, REVISION)).toBe(`${subpageBase}/history?cursor=${REVISION}`);
		expect(resolveDiscussionPath(address)).toBe(`${subpageBase}/discussion`);
		expect(resolveDiscussionPath(address, REVISION)).toBe(
			`${subpageBase}/discussion?cursor=${REVISION}`
		);
		expect(resolveLanguageHistoryPath(address)).toBe(`${subpageBase}/history/language`);
		expect(resolveLanguageHistoryPath(address, REVISION)).toBe(
			`${subpageBase}/history/language?cursor=${REVISION}`
		);
		expect(resolveRevisionPath(address, REVISION)).toBe(`${subpageBase}/revisions/${REVISION}`);
		expect(resolveComparisonFormPath(address)).toBe(`${subpageBase}/compare`);
		expect(resolveComparisonPath(address, { to: REVISION })).toBe(
			`${subpageBase}/compare?to=${REVISION}`
		);
		expect(resolveComparisonPath(address, { from: PARENT_REVISION, to: REVISION })).toBe(
			`${subpageBase}/compare?from=${PARENT_REVISION}&to=${REVISION}`
		);
	});
});
