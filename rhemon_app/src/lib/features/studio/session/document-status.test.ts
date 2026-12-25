// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import type { RevisionInfo } from '#lib/features/articles/api.ts';
import type { SyncStatus } from '../drafts/draft-sync.svelte.ts';
import { describeDocumentStatus } from './document-status.ts';

const REVISION: RevisionInfo = {
	id: '01a28861-2eb4-7eae-969b-b9d355036e99',
	parentId: null,
	author: { id: '01a28861-2eb4-7eae-969b-b9d355036e9a', username: 'ada', kind: 'user' },
	summary: '',
	createdAt: '2026-12-18T10:30:00Z'
};

function describeStatus(status: SyncStatus, overrides: { canBackUp?: boolean } = {}) {
	return describeDocumentStatus({
		status,
		revision: REVISION,
		profile: null,
		canBackUp: true,
		...overrides
	});
}

describe('describeDocumentStatus', () => {
	it('names the published revision an unchanged document was opened from', () => {
		const status = describeStatus({ kind: 'unchanged' });
		expect(status).toMatchObject({ label: 'Published', tone: 'neutral' });
		expect(status.detail).toContain('December 18, 2026, 10:30 UTC by ada');
	});

	it('leaves out an author that cannot be resolved', () => {
		const status = describeDocumentStatus({
			status: { kind: 'unchanged' },
			revision: { ...REVISION, author: null },
			profile: null,
			canBackUp: true
		});
		expect(status.detail).toBe('Published revision of December 18, 2026, 10:30 UTC.');
	});

	it('does not call a new article published', () => {
		const status = describeDocumentStatus({
			status: { kind: 'unchanged' },
			revision: undefined,
			profile: null,
			canBackUp: true
		});
		expect(status.label).toBe('New article');
	});

	it.each([
		{ visibility: 'public', label: 'Published' },
		{ visibility: 'private', label: 'Private' }
	] as const)('calls a $visibility profile page $label', ({ visibility, label }) => {
		const published = {
			revisionId: REVISION.id,
			publishedAt: REVISION.createdAt,
			language: 'en',
			visibility,
			redactionGeneration: 0,
			document: { schema: 1, root: 'root', nodes: {}, sources: {} }
		};
		const status = describeDocumentStatus({
			status: { kind: 'unchanged' },
			revision: undefined,
			profile: { published },
			canBackUp: true
		});
		expect(status.label).toBe(label);
	});

	it('warns when unsaved changes cannot be kept in the browser', () => {
		const status = describeStatus({ kind: 'pending' }, { canBackUp: false });
		expect(status).toMatchObject({ label: 'Unsaved changes', tone: 'attention' });
		expect(status.detail).toContain('lost if you close this tab');
	});

	it('tells being offline apart from a rejected document', () => {
		const offline = describeStatus({
			kind: 'troubled',
			trouble: { failure: { kind: 'unreachable' }, retrying: true }
		});
		const rejected = describeStatus({
			kind: 'troubled',
			trouble: {
				failure: { kind: 'error', status: 400, code: 'invalid_frame', retryAfterSeconds: null },
				retrying: false
			}
		});
		expect(offline.label).toBe('Offline');
		expect(rejected.label).toBe('Not saved');
		expect(rejected.detail).toContain('invalid position or size');
	});

	it('names a conflict', () => {
		const status = describeStatus({ kind: 'paused', pause: { kind: 'missing' } });
		expect(status).toMatchObject({ label: 'Draft deleted', tone: 'attention' });
	});
});
