// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, describe, expect, it, vi } from 'vitest';
import type { ArticleDocument } from '#lib/features/documents/types.ts';
import granite from '#lib/fixtures/documents/granite.json';
import markers from '#lib/fixtures/documents/redaction-markers.json';
import { readArticleDryRun } from './api.ts';
import {
	findArticleCandidates,
	loadArticleHistory,
	type ArticleHistory
} from './article-history.ts';
import { describeRevisionEffects, hasDifferentWordings } from './effect.ts';
import {
	buildDocumentOutline,
	describeOutlineItem,
	findOutlineItems,
	listOutlineMedia,
	type OutlineItem
} from './outline.ts';
import {
	createArticleDryRun,
	createRevisionPreview,
	FIRST_ID,
	HEAD_ID,
	MIDDLE_ID
} from './redaction-api.fixture.ts';
import type { ArticleTargets } from './request.ts';
import { ArticleSelection, ProfileSelection, toggleElement } from './selection.svelte.ts';
import { readUsernameInput } from './subject.ts';
import { validateArticleSelection, validateProfileSelection } from './validation.ts';

const ARTICLE_ID = '01a29000-0000-7000-8000-00000000000b';
const PARAGRAPH_ID = '01a28861-2eba-7d34-880e-31973429caf9';
const PARAGRAPH_NODE_ID = '01a28861-2ebb-7e9b-89f5-aa60ac9a5198';
const CITATION_ID = '01a28861-2eb8-7efc-a726-b4475181b4d8';
const LIST_ID = '01a28861-2ed5-7250-b23d-b96efb6fb711';
const FACT_ID = '01a28861-2ebf-7577-b622-1da4ee0c70fc';
const FIGURE_ID = '01a28861-2ebd-7146-bb53-cdbaba51601a';
const SECTION_ID = '01a28861-2eca-75b1-b8de-4d6748fa5188';

const outline = buildDocumentOutline(granite);
const markerOutline = buildDocumentOutline(markers as unknown as ArticleDocument);

const history: ArticleHistory = {
	articleId: ARTICLE_ID,
	title: 'Granite',
	language: 'en',
	headRevisionId: HEAD_ID,
	versions: [HEAD_ID, MIDDLE_ID, FIRST_ID].map((id) => ({
		id,
		createdAt: '2026-12-01T10:00:00Z',
		author: 'ada',
		summary: '',
		summaryRemoved: false,
		contentRemoved: false
	})),
	addresses: [],
	reasons: []
};

function find(id: string): OutlineItem {
	const [item] = findOutlineItems(outline, new Set([id]));
	return item;
}

function listAll(items: readonly OutlineItem[]): OutlineItem[] {
	return items.flatMap((item) => [item, ...listAll(item.items)]);
}

afterEach(() => vi.unstubAllGlobals());

describe('the outline of a version', () => {
	it('offers every part with its text', () => {
		expect(outline.content[0]).toMatchObject({ kind: 'title', text: 'Granite' });
		expect(find(PARAGRAPH_ID)).toMatchObject({ kind: 'paragraph', selectable: true });
		expect(find(PARAGRAPH_ID).text).toContain('Granite is a coarse-grained');
		expect(find(CITATION_ID).kind).toBe('citation');
		expect(find(CITATION_ID).text).not.toBe('');
		expect(find(LIST_ID).items.map(({ text }) => text)).toContain('Monuments and memorials');
		expect(find(FACT_ID)).toMatchObject({ kind: 'fact', text: 'Rock type: Intrusive igneous' });
		expect(find(FIGURE_ID).text).toContain('A weathered slab of reddish granite');
		expect(outline.sources).toHaveLength(Object.keys(granite.sources).length);
		expect(outline.sources.every(({ text }) => text !== '')).toBe(true);
	});

	it('finds a paragraph by the text element around it', () => {
		expect(find(PARAGRAPH_NODE_ID).id).toBe(PARAGRAPH_ID);
	});

	it('describes a section with the text inside', () => {
		expect(describeOutlineItem(find(SECTION_ID))).toContain('Composition · In the classification');
	});

	it('lists images', () => {
		expect(listOutlineMedia(outline.content).map(({ id }) => id)).toEqual([FIGURE_ID]);
	});

	it('does not offer content that is already removed', () => {
		const items = listAll([...markerOutline.content, ...markerOutline.sources]);
		const removed = items.filter(({ kind }) => kind === 'removed');
		expect(removed.length).toBeGreaterThan(0);
		expect(removed.every(({ selectable }) => !selectable)).toBe(true);
		const sources = markerOutline.sources.map(({ selectable }) => selectable);
		expect(sources).toEqual([true, false, true, false]);
	});
});

describe('the selection', () => {
	it('replaces parts inside a selected section', () => {
		const selection = new ArticleSelection();
		const section = find(SECTION_ID);
		toggleElement(selection.elements, section.items[1], '1 December');
		toggleElement(selection.elements, section, '1 December');
		expect([...selection.elements.keys()]).toEqual([SECTION_ID]);
		toggleElement(selection.elements, section, '1 December');
		expect(selection.elements.size).toBe(0);
	});

	it.each([
		['every', [HEAD_ID, MIDDLE_ID, FIRST_ID]],
		['earlier', 'all'],
		['chosen', [MIDDLE_ID]]
	] as const)('resolves the scope %s', (scope, revisions) => {
		const selection = new ArticleSelection();
		toggleElement(selection.elements, find(PARAGRAPH_ID), null);
		selection.versions.add(MIDDLE_ID);
		selection.scope = scope;
		expect(selection.toTargets(history)).toMatchObject({ revisions, elements: [PARAGRAPH_ID] });
	});

	it('asks for the versions before a removal of text', () => {
		const selection = new ArticleSelection();
		expect(validateArticleSelection(selection, history)?.field).toBe('selection');
		toggleElement(selection.elements, find(PARAGRAPH_ID), null);
		expect(validateArticleSelection(selection, history)?.field).toBe('scope');
		selection.scope = 'chosen';
		expect(validateArticleSelection(selection, history)?.field).toBe('versions');
		selection.versions.add(FIRST_ID);
		expect(validateArticleSelection(selection, history)).toBeNull();
	});

	it('drops chosen parts when no content is removed', () => {
		const selection = new ArticleSelection();
		toggleElement(selection.elements, find(PARAGRAPH_ID), null);
		selection.mode = 'none';
		selection.summaries.add(FIRST_ID);
		expect(selection.toTargets(history)).toMatchObject({ elements: null, summaries: [FIRST_ID] });
		expect(validateArticleSelection(selection, history)).toBeNull();
	});

	it('needs at least one part of a profile', () => {
		const selection = new ProfileSelection();
		expect(validateProfileSelection(selection)?.field).toBe('selection');
		selection.biography = true;
		expect(validateProfileSelection(selection)).toBeNull();
	});

	it.each(['ada', '@Ada', ' ada ', 'https://rhemon.example/@ada', '/@ada?tab=1'])(
		'reads the username from %j',
		(input) => expect(readUsernameInput(input)).toBe('ada')
	);
});

describe('describing the effect of a check', () => {
	function describeKinds(revisions: unknown[], targets: Partial<ArticleTargets>) {
		const effect = readArticleDryRun(createArticleDryRun({ revisions }));
		if (effect === null) throw new Error('The check is invalid');
		return describeRevisionEffects(effect, {
			revisions: 'all',
			elements: [PARAGRAPH_ID],
			summaries: [],
			addresses: [],
			addressChangeReasons: [],
			media: [],
			...targets
		}).map(({ kind }) => kind);
	}

	it('lists the newest version first', () => {
		const revisions = [
			createRevisionPreview(FIRST_ID, { treatment: 'redacted' }),
			createRevisionPreview(MIDDLE_ID, { treatment: 'unchanged' }),
			createRevisionPreview(HEAD_ID, { treatment: 'remapped' })
		];
		expect(describeKinds(revisions, {})).toEqual(['keeps-content', 'still-contains', 'removed']);
	});

	it('does not call the current version cleaned when it was not selected', () => {
		const head = createRevisionPreview(HEAD_ID, { treatment: 'redacted', redacts_summary: true });
		expect(describeKinds([head], { revisions: 'all' })).toEqual(['keeps-content']);
		expect(describeKinds([head], { revisions: [HEAD_ID] })).toEqual(['removed']);
	});

	it('separates versions that lose only their summary', () => {
		const revisions = [
			createRevisionPreview(FIRST_ID, { treatment: 'unchanged', redacts_summary: true }),
			createRevisionPreview(HEAD_ID)
		];
		expect(describeKinds(revisions, {})).toEqual(['untouched', 'summary-only']);
	});

	it('notices different wordings of the same part', () => {
		const createCheck = (digest: string) =>
			readArticleDryRun(
				createArticleDryRun({
					revisions: [
						createRevisionPreview(FIRST_ID, { elements: [{ id: PARAGRAPH_ID, digest: 'a' }] }),
						createRevisionPreview(HEAD_ID, { elements: [{ id: PARAGRAPH_ID, digest }] })
					]
				})
			);
		const [same, different] = [createCheck('a'), createCheck('b')];
		expect(same && hasDifferentWordings(same)).toBe(false);
		expect(different && hasDifferentWordings(different)).toBe(true);
	});
});

describe('finding the article', () => {
	const article = {
		id: ARTICLE_ID,
		slug: 'granite',
		language: 'en',
		title: 'Granite',
		revision: {
			id: HEAD_ID,
			parent_id: null,
			author: null,
			summary: '',
			created_at: '2026-12-01T10:00:00Z'
		},
		document: granite
	};

	function serve(answers: Record<string, () => Response>) {
		const requests: string[] = [];
		vi.stubGlobal('fetch', (input: RequestInfo | URL) => {
			const path = input instanceof Request ? input.url : String(input);
			requests.push(path);
			const answer = Object.entries(answers).find(([prefix]) => path.startsWith(prefix));
			return Promise.resolve(
				answer?.[1]() ??
					Response.json({ error: { code: 'not_found', message: '' } }, { status: 404 })
			);
		});
		return requests;
	}

	const busy = () =>
		Response.json({ error: { code: 'service_busy', message: '' } }, { status: 503 });

	it('opens an address while the search is unavailable', async () => {
		const requests = serve({
			'/api/v1/search': busy,
			'/api/v1/articles/en%3Agranite': () => Response.json(article)
		});
		const found = await findArticleCandidates('https://rhemon.example/articles/en/granite');
		expect(found.candidates).toEqual([{ id: ARTICLE_ID, title: 'Granite', language: 'en' }]);
		expect(found.searchFailed).toBe(false);
		expect(requests.some((path) => path.startsWith('/api/v1/search'))).toBe(false);
	});

	it('reports a failed title search', async () => {
		serve({ '/api/v1/search': busy });
		const found = await findArticleCandidates('Coarse granite');
		expect(found).toEqual({ candidates: [], searchFailed: true, failure: null });
	});

	it('collects versions, earlier addresses and reasons from every page', async () => {
		const revision = (id: string) => ({
			id,
			parent_id: null,
			author: { id: ARTICLE_ID, username: 'ada' },
			summary: 'Wrong',
			summary_redacted: false,
			created_at: '2026-12-01T10:00:00Z',
			redacted_at: null
		});
		const head = {
			id: ARTICLE_ID,
			title: 'Granite',
			language: 'en',
			slug: 'granite',
			head_revision_id: HEAD_ID
		};
		const change = {
			id: FIRST_ID,
			kind: 'address',
			previous_address_id: MIDDLE_ID,
			previous_language: 'en',
			previous_slug: 'granit',
			address_id: HEAD_ID,
			language: 'en',
			slug: 'granite',
			reason: 'Spelling',
			created_at: '2026-12-02T10:00:00Z'
		};
		serve({
			[`/api/v1/articles/${ARTICLE_ID}/revisions?limit=100&cursor=next`]: () =>
				Response.json({ ...head, revisions: [revision(FIRST_ID)], next_cursor: null }),
			[`/api/v1/articles/${ARTICLE_ID}/revisions`]: () =>
				Response.json({ ...head, revisions: [revision(HEAD_ID)], next_cursor: 'next' }),
			[`/api/v1/articles/${ARTICLE_ID}/language-address-changes`]: () =>
				Response.json({ ...head, changes: [change], next_cursor: null })
		});
		const loaded = await loadArticleHistory(ARTICLE_ID);
		expect(loaded.ok && loaded.value.versions.map(({ id }) => id)).toEqual([HEAD_ID, FIRST_ID]);
		expect(loaded.ok && loaded.value.addresses).toEqual([
			{ id: MIDDLE_ID, language: 'en', slug: 'granit' }
		]);
		expect(loaded.ok && loaded.value.reasons).toEqual([
			{ id: FIRST_ID, reason: 'Spelling', createdAt: '2026-12-02T10:00:00Z' }
		]);
	});
});
