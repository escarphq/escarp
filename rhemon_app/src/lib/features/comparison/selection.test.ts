// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it, vi } from 'vitest';
import type { RevisionInfo, RevisionPage } from '#lib/features/articles/api.ts';
import {
	createRevisionBody,
	EDIT_REVISION_ID,
	HEAD_REVISION_ID,
	PARENT_REVISION_ID,
	ROOT_REVISION_ID
} from '#lib/testing/comparison-fixtures.ts';
import { chooseVersions, listOtherPageVersions, loadSelectedVersions } from './selection.ts';

function createRevision(id: string, parentId: string | null): RevisionInfo {
	return { id, parentId, author: null, summary: '', createdAt: '2026-12-01T09:00:00Z' };
}

const head = createRevision(HEAD_REVISION_ID, EDIT_REVISION_ID);
const edit = createRevision(EDIT_REVISION_ID, PARENT_REVISION_ID);
const parent = createRevision(PARENT_REVISION_ID, ROOT_REVISION_ID);
const root = createRevision(ROOT_REVISION_ID, null);

function createPage(...revisions: RevisionInfo[]): RevisionPage {
	return {
		slug: 'granite',
		language: 'en',
		title: 'Granite',
		headRevisionId: HEAD_REVISION_ID,
		revisions,
		nextCursor: null
	};
}

describe('chooseVersions', () => {
	it('starts with the newest version and its predecessor', () => {
		expect(chooseVersions(createPage(head, edit, parent), {})).toEqual({
			from: EDIT_REVISION_ID,
			to: HEAD_REVISION_ID
		});
	});

	it('keeps a newer version from another page and offers the first one here', () => {
		expect(chooseVersions(createPage(parent, root), { to: head })).toEqual({
			from: PARENT_REVISION_ID,
			to: HEAD_REVISION_ID
		});
	});

	it('leaves the older side open when the page has none', () => {
		expect(chooseVersions(createPage(edit), {}).from).toBeUndefined();
	});
});

describe('loadSelectedVersions', () => {
	it('loads a version of another page and ignores invalid ones', async () => {
		const fetch = vi.fn(() =>
			Promise.resolve(
				Response.json({
					id: 'article',
					slug: 'granite',
					title: 'Granite',
					language: 'en',
					revision: createRevisionBody(HEAD_REVISION_ID, EDIT_REVISION_ID),
					document: { schema: 1, root: 'root', nodes: {}, sources: {} }
				})
			)
		);
		const parameters = new URLSearchParams({ from: '../secret', to: HEAD_REVISION_ID });
		const page = createPage(parent, root);

		const selected = await loadSelectedVersions(fetch, 'en:granite', parameters, page);

		expect(fetch).toHaveBeenCalledTimes(1);
		expect(selected.from).toBeUndefined();
		expect(listOtherPageVersions(page, selected).map(({ id }) => id)).toEqual([HEAD_REVISION_ID]);
	});

	it('ignores the newest version as the older side and the first as the newer side', async () => {
		const parameters = new URLSearchParams({ from: HEAD_REVISION_ID, to: ROOT_REVISION_ID });

		expect(
			await loadSelectedVersions(vi.fn(), 'granite', parameters, createPage(head, root))
		).toEqual({});
	});
});
