// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import type { RevisionInfo } from '#lib/features/articles/api.ts';
import { describeDocumentStatus } from './document-status.ts';

const REVISION: RevisionInfo = {
	id: '01a28861-2eb4-7eae-969b-b9d355036e99',
	parentId: null,
	author: { id: '01a28861-2eb4-7eae-969b-b9d355036e9a', username: 'ada' },
	summary: '',
	createdAt: '2026-12-18T10:30:00Z'
};

describe('describeDocumentStatus', () => {
	it('names the published revision an unchanged document was opened from', () => {
		const status = describeDocumentStatus(false, REVISION);
		expect(status).toMatchObject({ label: 'Published', tone: 'neutral' });
		expect(status.detail).toContain('December 18, 2026, 10:30 UTC by ada');
	});

	it('leaves out an author that cannot be resolved', () => {
		const status = describeDocumentStatus(false, { ...REVISION, author: null });
		expect(status.detail).toBe('Published revision of December 18, 2026, 10:30 UTC.');
	});

	it('reports unsaved changes without claiming they were saved', () => {
		const status = describeDocumentStatus(true, REVISION);
		expect(status).toMatchObject({ label: 'Unsaved changes', tone: 'attention' });
		expect(status.detail).toContain('not stored');
	});
});
