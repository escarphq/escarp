// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import type { ArticleDocument } from '#lib/features/documents/types.ts';
import { renderDocumentFormulas } from '#lib/features/formulas/document-formulas.ts';
import {
	closePage,
	createArticle,
	findNode,
	openPage,
	signInTestAccount
} from '#lib/testing/page-harness.ts';
import ArticlePage from '../../../routes/articles/[[language=content_language]]/[slug]/+page.svelte';

const WINDOW_WIDTH = 1280;
const HEARTBEAT_MS = 10;
const MIN_HEARTBEATS = 10;
const ENDLESS_WORKER = `
	addEventListener('message', ({ data }) => {
		if (data.tex === 'endless') for (;;);
		const element = { tag: 'mi', attributes: {}, children: [data.tex] };
		postMessage({ formula: { display: data.display, children: [element] } });
	});
	postMessage('ready');
`;

const document: ArticleDocument = {
	schema: 1,
	root: 'article',
	nodes: {
		article: { type: 'article', children: ['title', 'endless', 'harmless'] },
		title: { type: 'heading', content: [{ type: 'text', text: 'Endless' }] },
		endless: { type: 'formula', tex: 'endless' },
		harmless: { type: 'formula', tex: 'x' }
	},
	sources: {}
};

vi.mock('$app/state', () => import('#lib/testing/page-state.ts'));

let source: string;

beforeEach(() => {
	signInTestAccount();
	source = URL.createObjectURL(new Blob([ENDLESS_WORKER], { type: 'text/javascript' }));
	const NativeWorker = Worker;
	vi.stubGlobal(
		'Worker',
		class extends NativeWorker {
			constructor() {
				super(source);
			}
		}
	);
});

afterEach(async () => {
	URL.revokeObjectURL(source);
	await closePage();
});

it('shows the source of a formula that never finishes without blocking the page', async () => {
	let heartbeats = 0;
	const heart = setInterval(() => (heartbeats += 1), HEARTBEAT_MS);
	const formulas = await renderDocumentFormulas(document);
	clearInterval(heart);

	expect(heartbeats).toBeGreaterThan(MIN_HEARTBEATS);
	const article = createArticle(document);
	await openPage(WINDOW_WIDTH, ArticlePage, {
		params: { slug: article.slug },
		data: { article, versions: null, media: {}, formulas }
	});
	expect(findNode('endless').querySelector('pre')?.textContent).toBe('endless');
	expect(findNode('harmless').querySelector('math')?.textContent).toBe('x');
});
