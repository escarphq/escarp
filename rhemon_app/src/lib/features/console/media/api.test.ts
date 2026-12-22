// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { createMediaQuery, isPreviewable, readModeratedMedia } from './api.ts';
import { describeUsage, formatByteSize } from './labels.ts';
import { readMediaRemoval } from './removal.ts';

const moderated = {
	id: 'm1',
	owner: { id: 'u1', username: 'grace' },
	status: 'ready',
	visibility: 'unpublished',
	released: false,
	created_at: '2026-12-20T10:00:00Z',
	removed_at: null,
	removal_reason: null,
	byte_size: 2048,
	content_type: 'image/png',
	width: 640,
	height: 480,
	used_by: { revisions: 0, articles: 0, profiles: 0 }
};

describe('readModeratedMedia', () => {
	it('reads the metadata', () => {
		expect(readModeratedMedia(moderated)).toMatchObject({
			id: 'm1',
			owner: { username: 'grace' },
			byteSize: 2048,
			usedBy: { revisions: 0, articles: 0, profiles: 0, capped: false }
		});
	});

	it('reads whether the usage was counted only up to the limit', () => {
		const capped = { revisions: 1000, articles: 3, profiles: 1, capped: true };
		const media = readModeratedMedia({ ...moderated, used_by: capped });
		expect(media?.usedBy.capped).toBe(true);
		expect(media && describeUsage(media)).toBe(
			'At least 1,000 revisions in at least 3 articles, 1 profile'
		);
		const counted = readModeratedMedia({
			...moderated,
			used_by: { revisions: 2, articles: 1, profiles: 0, capped: false }
		});
		expect(counted && describeUsage(counted)).toBe('2 revisions in 1 article, 0 profiles');
		expect(readModeratedMedia({ ...moderated, used_by: { ...capped, capped: 'yes' } })).toBeNull();
	});

	it('tolerates unknown content types and rejects broken entries', () => {
		expect(readModeratedMedia({ ...moderated, content_type: 'image/avif' })?.contentType).toBe(
			'image/avif'
		);
		expect(readModeratedMedia({ ...moderated, status: 'lost' })).toBeNull();
		expect(readModeratedMedia({ ...moderated, used_by: { revisions: 1 } })).toBeNull();
		expect(readModeratedMedia({ ...moderated, width: -1 })).toBeNull();
	});
});

describe('isPreviewable', () => {
	it('only allows previews of public, ready media', () => {
		const media = readModeratedMedia(moderated);
		expect(media && isPreviewable(media)).toBe(false);
		const shown = readModeratedMedia({ ...moderated, visibility: 'public' });
		expect(shown && isPreviewable(shown)).toBe(true);
		const removed = readModeratedMedia({ ...moderated, visibility: 'public', status: 'removed' });
		expect(removed && isPreviewable(removed)).toBe(false);
	});
});

describe('createMediaQuery', () => {
	it('adds only the filters that are set', () => {
		expect(createMediaQuery({ owner: null, status: null, visibility: null }, null)).toBe(
			'limit=25'
		);
		expect(
			createMediaQuery(
				{ owner: { id: 'u1', username: 'grace' }, status: 'ready', visibility: 'public' },
				'c'
			)
		).toBe('limit=25&owner=u1&status=ready&visibility=public&cursor=c');
	});
});

describe('readMediaRemoval', () => {
	it('requires a reason and checks the optional case reference', () => {
		expect(readMediaRemoval({ reason: '', caseReference: '' })).toMatchObject({
			ok: false,
			errors: { reason: expect.any(String) as unknown }
		});
		expect(readMediaRemoval({ reason: 'privacy', caseReference: 'R 1' })).toMatchObject({
			ok: false,
			errors: { caseReference: expect.any(String) as unknown }
		});
		expect(readMediaRemoval({ reason: 'privacy', caseReference: ' R-1 ' })).toEqual({
			ok: true,
			removal: { reason: 'privacy', caseReference: 'R-1' }
		});
		expect(readMediaRemoval({ reason: 'copyright', caseReference: '' })).toEqual({
			ok: true,
			removal: { reason: 'copyright', caseReference: null }
		});
	});
});

describe('formatByteSize', () => {
	it('chooses a readable unit', () => {
		expect(formatByteSize(512)).toContain('512');
		expect(formatByteSize(2_500_000)).toContain('2.5');
	});
});
