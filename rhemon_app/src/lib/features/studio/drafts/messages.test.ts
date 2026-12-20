// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import type { ArticleDocument } from '#lib/features/documents/types.ts';
import { failWith } from './fake-services.ts';
import {
	describeDiagnostics,
	describeFailure,
	describeAddressChangeFailure,
	describeRejection
} from './messages.ts';

const DOCUMENT: ArticleDocument = {
	schema: 1,
	root: 'root',
	nodes: {
		root: { type: 'article', children: ['title', 'body', 'image'] },
		title: { type: 'heading', content: [] },
		body: {
			type: 'text',
			blocks: [
				{
					id: 'paragraph',
					type: 'paragraph',
					content: [{ id: 'citation', type: 'citation', sources: ['gone'] }]
				}
			]
		},
		image: { type: 'figure', media: 'media-1', alt: '' }
	},
	sources: {}
};

describe('describeDiagnostics', () => {
	it('points to the element that contains the reported location', () => {
		const problems = describeDiagnostics(DOCUMENT, [
			{ code: 'invalid_text', location: 'title' },
			{ code: 'unknown_source', location: 'citation' },
			{ code: 'invalid_figure', location: null }
		]);
		expect(problems.map(({ nodeId }) => nodeId)).toEqual(['title', 'body', undefined]);
	});
});

describe('describeRejection', () => {
	it('finds the image of rejected media', () => {
		const failure = failWith(409, 'media_not_released', { media_id: 'media-1' });
		expect(describeRejection(DOCUMENT, failure)?.nodeId).toBe('image');
	});

	it('leaves failures that are not about the document to the general message', () => {
		expect(describeRejection(DOCUMENT, failWith(409, 'slug_taken'))).toBeUndefined();
	});
});

describe('describeFailure', () => {
	it('explains which draft limit is reached', () => {
		const failure = failWith(409, 'draft_quota_exceeded', { drafts: 100, draft_limit: 100 });
		expect(describeFailure(failure)).toContain('100 drafts');
	});

	it('never claims success for unknown codes', () => {
		expect(describeFailure(failWith(400, 'some_new_code'))).toContain('some new code');
	});
});

describe('describeAddressChangeFailure', () => {
	it('tells the limits apart and says when to try again', () => {
		const account = failWith(429, 'rate_limited', undefined, 7200);
		const article = failWith(429, 'article_address_limit', undefined, 7200);
		expect(describeAddressChangeFailure(account)).toMatch(/too often.*2 hours/);
		expect(describeAddressChangeFailure(article)).toMatch(
			/This article.*2 hours.*earlier addresses/
		);
	});

	it('describes every other failure like the rest of Studio', () => {
		const failure = failWith(401, 'unauthenticated');
		expect(describeAddressChangeFailure(failure)).toBe(describeFailure(failure));
		expect(describeAddressChangeFailure({ kind: 'unreachable' })).toContain('not be reached');
	});
});
