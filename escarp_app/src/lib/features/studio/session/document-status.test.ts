// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { describeDocumentStatus } from './document-status.ts';

describe('describeDocumentStatus', () => {
	it('marks an unchanged sample document as a demo', () => {
		expect(describeDocumentStatus(false)).toMatchObject({ label: 'Demo', tone: 'neutral' });
	});

	it('reports unsaved changes without claiming they were saved', () => {
		const status = describeDocumentStatus(true);
		expect(status).toMatchObject({ label: 'Unsaved changes', tone: 'attention' });
		expect(status.detail).toContain('not stored');
	});
});
