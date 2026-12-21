// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it, vi } from 'vitest';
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
	it('explains a protected article and a restricted account', () => {
		expect(describeFailure(failWith(403, 'article_protected'))).toContain('article is protected');
		expect(describeFailure(failWith(403, 'account_restricted'))).toContain('account is restricted');
	});

	it('explains redaction rejections', () => {
		expect(describeFailure(failWith(409, 'redacted_title'))).toContain(
			'Give the article a new title'
		);
		expect(describeFailure(failWith(400, 'invalid_redaction_marker'))).toContain('removal notice');
	});

	it('explains which draft limit is reached', () => {
		const failure = failWith(409, 'draft_quota_exceeded', { drafts: 100, draft_limit: 100 });
		expect(describeFailure(failure)).toContain('100 drafts');
	});

	it('explains server errors, timeouts and unreadable answers in plain words', () => {
		expect(describeFailure(failWith(500, 'internal_error'))).toBe(
			'Rhemon has a problem on its side and could not finish this. Try again later.'
		);
		expect(describeFailure(failWith(502, 'unknown'))).toContain('Try again later');
		expect(describeFailure(failWith(504, 'unknown'))).toContain('took too long');
		expect(describeFailure(failWith(400, 'unknown'))).not.toContain('unknown');
		expect(describeFailure(failWith(503, 'service_busy'))).toContain('a lot of requests');
	});

	it('tells offline from an unreachable server', () => {
		vi.stubGlobal('navigator', { onLine: false });
		expect(describeFailure({ kind: 'unreachable' })).toContain('offline');
		vi.stubGlobal('navigator', { onLine: true });
		expect(describeFailure({ kind: 'unreachable' })).toContain('Check your connection');
		vi.unstubAllGlobals();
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
		expect(describeAddressChangeFailure({ kind: 'unreachable' })).toContain('could not be reached');
	});
});
