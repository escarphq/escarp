// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it, vi } from 'vitest';
import {
	createComparisonBody,
	createRevisionBody,
	EDIT_REVISION_ID,
	HEAD_REVISION_ID,
	PARENT_REVISION_ID,
	ROOT_REVISION_ID
} from '#lib/testing/comparison-fixtures.ts';
import type { PageLoadEvent } from './$types';
import { load } from './+page.ts';

const PATH = '/articles/en/granite/compare';

function loadPage(search: string, comparison: unknown = createComparisonBody([])) {
	const fetch = vi.fn((path: string) =>
		Promise.resolve(
			path.includes('/comparison?')
				? Response.json(comparison)
				: Response.json({
						head_revision_id: HEAD_REVISION_ID,
						slug: 'granite',
						title: 'Granite',
						language: 'en',
						revisions: [
							createRevisionBody(HEAD_REVISION_ID, EDIT_REVISION_ID),
							createRevisionBody(EDIT_REVISION_ID, PARENT_REVISION_ID)
						],
						next_cursor: null
					})
		)
	);
	return load({
		params: { language: 'en', slug: 'granite' },
		url: new URL(`https://rhemon.example${PATH}${search}`),
		fetch,
		setHeaders: vi.fn()
	} as unknown as PageLoadEvent);
}

describe('the comparison route', () => {
	it('provides the current version and the next change', async () => {
		const data = await loadPage(`?from=${PARENT_REVISION_ID}&to=${EDIT_REVISION_ID}`);

		expect(data).toMatchObject({
			headRevisionId: HEAD_REVISION_ID,
			nextRevisionId: HEAD_REVISION_ID
		});
	});

	it('puts the older version first', async () => {
		const reversed = createComparisonBody([], {
			from: createRevisionBody(EDIT_REVISION_ID, PARENT_REVISION_ID),
			to: createRevisionBody(ROOT_REVISION_ID, null)
		});

		await expect(
			loadPage(`?from=${EDIT_REVISION_ID}&to=${ROOT_REVISION_ID}`, reversed)
		).rejects.toMatchObject({
			status: 307,
			location: `${PATH}?from=${ROOT_REVISION_ID}&to=${EDIT_REVISION_ID}`
		});
	});

	it('leads to the history while the newer version is missing', async () => {
		await expect(loadPage(`?from=${ROOT_REVISION_ID}`)).rejects.toMatchObject({
			status: 307,
			location: `/articles/en/granite/history?from=${ROOT_REVISION_ID}`
		});
	});

	it('rejects an invalid version without asking the API', async () => {
		await expect(loadPage('?to=../secret')).rejects.toMatchObject({ status: 404 });
	});
});
