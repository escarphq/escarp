// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, describe, expect, it, vi } from 'vitest';
import { userEvent } from 'vitest/browser';
import type { RevisionInfo, RevisionPage } from '#lib/features/articles/api.ts';
import RevisionHistory from '#lib/features/articles/RevisionHistory.svelte';
import {
	EDIT_REVISION_ID,
	HEAD_REVISION_ID,
	PARENT_REVISION_ID,
	ROOT_REVISION_ID
} from '#lib/testing/comparison-fixtures.ts';
import { closePage, openPage, query, signOutTestAccount } from '#lib/testing/page-harness.ts';

const WIDTH = 1280;
const NARROW_WIDTH = 320;

vi.mock('$app/state', () => import('#lib/testing/page-state.ts'));

afterEach(closePage);

function createRevision(id: string, parentId: string | null): RevisionInfo {
	return {
		id,
		parentId,
		author: { id: 'editor', username: 'editor', kind: 'user' },
		summary: 'Describe the grain size',
		createdAt: `2026-12-0${id.at(-1)}T09:15:00Z`
	};
}

const head = createRevision(HEAD_REVISION_ID, EDIT_REVISION_ID);
const edit = createRevision(EDIT_REVISION_ID, PARENT_REVISION_ID);
const parent = createRevision(PARENT_REVISION_ID, ROOT_REVISION_ID);
const root = createRevision(ROOT_REVISION_ID, null);

async function openHistory(width: number, props: Record<string, unknown> = {}): Promise<void> {
	signOutTestAccount();
	const page: RevisionPage = {
		headRevisionId: HEAD_REVISION_ID,
		slug: 'granite',
		language: 'en',
		title: 'Granite',
		revisions: [head, edit, parent],
		nextCursor: PARENT_REVISION_ID
	};
	await openPage(width, RevisionHistory, { page, isFirstPage: true, ...props });
}

function readChoice(): Record<string, string> {
	const form = query('main form') as HTMLFormElement;
	return Object.fromEntries(new FormData(form)) as Record<string, string>;
}

function findRadio(name: string): HTMLInputElement {
	const label = Array.from(document.querySelectorAll('label')).find(
		(candidate) => candidate.textContent.trim() === name
	);
	if (!label?.control) throw new Error(`${name} is missing`);
	return label.control as HTMLInputElement;
}

function findLinks(text: string): HTMLAnchorElement[] {
	return Array.from(document.querySelectorAll('a')).filter((link) =>
		link.textContent.trim().startsWith(text)
	);
}

describe('choosing versions in the history', () => {
	it('submits the newest version and its predecessor by default', async () => {
		await openHistory(WIDTH);

		const form = query('main form') as HTMLFormElement;
		expect(form.method).toBe('get');
		expect(new URL(form.action).pathname).toBe('/articles/en/granite/compare');
		expect(readChoice()).toEqual({ from: EDIT_REVISION_ID, to: HEAD_REVISION_ID });
	});

	it('offers no impossible choices', async () => {
		await openHistory(WIDTH, {
			page: {
				headRevisionId: HEAD_REVISION_ID,
				slug: 'granite',
				language: 'en',
				title: 'Granite',
				revisions: [head, root],
				nextCursor: null
			}
		});

		const values = Array.from(document.querySelectorAll<HTMLInputElement>('main input')).map(
			({ name, value }) => [name, value]
		);
		expect(values).toEqual([
			['to', HEAD_REVISION_ID],
			['from', ROOT_REVISION_ID]
		]);
	});

	it('is operable with the keyboard and carries the choice to the next page', async () => {
		await openHistory(WIDTH);
		const [olderVersions] = findLinks('Older revisions');
		expect(olderVersions.search).toBe(`?cursor=${PARENT_REVISION_ID}`);

		findRadio('Older version: December 3, 2026, 09:15 UTC').focus();
		await userEvent.keyboard('{ArrowDown}');

		expect(readChoice().from).toBe(PARENT_REVISION_ID);
		await vi.waitFor(() =>
			expect(olderVersions.search).toBe(
				`?cursor=${PARENT_REVISION_ID}&from=${PARENT_REVISION_ID}&to=${HEAD_REVISION_ID}`
			)
		);
	});

	it('keeps a version that was chosen on another page', async () => {
		await openHistory(WIDTH, {
			page: {
				headRevisionId: HEAD_REVISION_ID,
				slug: 'granite',
				language: 'en',
				title: 'Granite',
				revisions: [parent, root],
				nextCursor: null
			},
			isFirstPage: false,
			selected: { to: head }
		});

		expect(readChoice()).toEqual({ from: PARENT_REVISION_ID, to: HEAD_REVISION_ID });
		expect(query('main form').textContent).toContain('Chosen on another page');
	});

	it('links every version to its own changes except the first', async () => {
		await openHistory(WIDTH, {
			page: {
				headRevisionId: HEAD_REVISION_ID,
				slug: 'granite',
				language: 'en',
				title: 'Granite',
				revisions: [parent, root],
				nextCursor: null
			}
		});

		const links = findLinks('Changes');
		expect(links).toHaveLength(1);
		expect(links[0].getAttribute('href')).toBe(
			`/articles/en/granite/compare?from=${ROOT_REVISION_ID}&to=${PARENT_REVISION_ID}`
		);
	});

	it('links a version that undid changes to these changes', async () => {
		await openHistory(WIDTH, {
			page: {
				headRevisionId: HEAD_REVISION_ID,
				slug: 'granite',
				language: 'en',
				title: 'Granite',
				revisions: [{ ...head, summary: '', revertedRevisionId: EDIT_REVISION_ID }, edit],
				nextCursor: null
			}
		});

		const [link] = findLinks('Undid the changes of December 3, 2026');
		expect(link.getAttribute('href')).toBe(`/articles/en/granite/compare?to=${EDIT_REVISION_ID}`);
		expect(query('main form').textContent).not.toContain('No edit summary');
	});

	it('fits a narrow screen with large enough targets', async () => {
		await openHistory(NARROW_WIDTH);

		expect(document.documentElement.scrollWidth).toBeLessThanOrEqual(NARROW_WIDTH);
		for (const label of document.querySelectorAll('main form label')) {
			const { width, height } = label.getBoundingClientRect();
			expect(Math.min(width, height)).toBeGreaterThanOrEqual(24);
		}
	});
});
