// SPDX-License-Identifier: AGPL-3.0-only

import { render } from 'svelte/server';
import { describe, expect, it, vi } from 'vitest';
import { createChange } from '#lib/testing/changes.ts';
import ChangesView from './ChangesView.svelte';
import type { ChangesPageData } from './load.ts';

vi.mock('$app/state', () => import('#lib/testing/page-state.ts'));
vi.mock('$app/navigation', () => ({ invalidateAll: () => Promise.resolve() }));

const NO_FILTER = { kind: null, language: null, bots: null, cursor: null };

function renderView(data: ChangesPageData): string {
	return render(ChangesView, {
		props: {
			data,
			basePath: '/changes',
			emptyText: 'No changes have been published yet.',
			paginationLabel: 'Changes pages'
		}
	}).body;
}

describe('ChangesView', () => {
	it('keeps the filter in a form that works without JavaScript', () => {
		const html = renderView({
			query: { kind: 'edited', language: 'de', bots: null, cursor: null },
			changes: { changes: [createChange()], nextCursor: null }
		});

		expect(html).toMatch(/<form [^>]*method="GET"[^>]*action="\/changes"/);
		expect(html).toMatch(/<select [^>]*name="language"/);
		expect(html).toMatch(/<select [^>]*name="kind"/);
		expect(html).toMatch(/<option value="de" selected[^>]*>German<\/option>/);
		expect(html).toMatch(/<option value="edited" selected[^>]*>Edited<\/option>/);
		expect(html).toContain('<a href="/changes">Clear filter</a>');
	});

	it('offers no reset without a filter', () => {
		const html = renderView({
			query: NO_FILTER,
			changes: { changes: [createChange()], nextCursor: null }
		});

		expect(html).not.toContain('Clear filter');
		expect(html).not.toContain('Changes pages');
	});

	it('links older and newest pages and keeps the filter', () => {
		const html = renderView({
			query: { kind: 'edited', language: null, bots: null, cursor: 'current' },
			changes: { changes: [createChange()], nextCursor: 'next page' }
		});

		expect(html).toContain('href="/changes?kind=edited">Newest changes</a>');
		expect(html).toContain('href="/changes?kind=edited&amp;cursor=next+page">Older changes</a>');
	});

	it('links only to older changes on the first page', () => {
		const html = renderView({
			query: NO_FILTER,
			changes: { changes: [createChange()], nextCursor: 'next' }
		});

		expect(html).toContain('href="/changes?cursor=next">Older changes</a>');
		expect(html).not.toContain('Newest changes');
	});

	it('explains an empty list', () => {
		const html = renderView({ query: NO_FILTER, changes: { changes: [], nextCursor: null } });

		expect(html).toContain('No changes have been published yet.');
	});

	it('explains an empty filtered list', () => {
		const html = renderView({
			query: { kind: 'created', language: null, bots: null, cursor: null },
			changes: { changes: [], nextCursor: null }
		});

		expect(html).toContain('No changes match this filter.');
		expect(html).not.toContain('No changes have been published yet.');
	});

	it('explains an empty page after the last change', () => {
		const html = renderView({
			query: { kind: null, language: null, bots: null, cursor: 'end' },
			changes: { changes: [], nextCursor: null }
		});

		expect(html).toContain('There are no older changes.');
		expect(html).toContain('href="/changes">Newest changes</a>');
	});

	it('shows an error with a retry button and keeps the filter', () => {
		const html = renderView({
			query: { kind: 'edited', language: null, bots: null, cursor: null },
			changes: null
		});

		expect(html).toContain('The changes could not be loaded right now.');
		expect(html).toContain('Try again');
		expect(html).toMatch(/<option value="edited" selected/);
		expect(html).not.toContain('Older changes');
	});
});
