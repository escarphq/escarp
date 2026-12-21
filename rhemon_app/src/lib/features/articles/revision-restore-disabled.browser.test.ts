// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, expect, it, vi } from 'vitest';
import { closePage, openPage, signInTestAccount } from '#lib/testing/page-harness.ts';
import RevisionNotice from './RevisionNotice.svelte';

const WIDTH = 1280;
const HEAD_REVISION_ID = '01a28e00-0000-7000-8000-000000000003';

vi.mock('$app/state', () => import('#lib/testing/page-state.ts'));

afterEach(closePage);

it('offers no restore button while Studio is disabled', async () => {
	signInTestAccount();
	await openPage(WIDTH, RevisionNotice, {
		address: { language: 'en', slug: 'granite' },
		revision: {
			id: '01a28e00-0000-7000-8000-000000000002',
			parentId: null,
			author: null,
			summary: 'Describe the grain size',
			createdAt: '2026-11-05T09:15:00Z'
		},
		headRevisionId: HEAD_REVISION_ID
	});

	const labels = Array.from(document.querySelectorAll('button')).map((button) =>
		button.textContent.trim()
	);
	expect(labels).not.toContain('Restore this version');
});
