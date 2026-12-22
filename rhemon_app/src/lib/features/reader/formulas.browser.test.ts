// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { ArticleDocument, DocumentNode } from '#lib/features/documents/types.ts';
import { renderDocumentFormulas } from '#lib/features/formulas/document-formulas.ts';
import { m } from '#lib/paraglide/messages.js';
import {
	closePage,
	createArticle,
	findNode,
	openPage,
	query,
	signInTestAccount
} from '#lib/testing/page-harness.ts';
import ArticlePage from '../../../routes/articles/[[language=content_language]]/[slug]/+page.svelte';

const MATHML_NAMESPACE = 'http://www.w3.org/1998/Math/MathML';
const LINE_TOLERANCE = 1;
const PROBE_DISTANCE = 4;

vi.mock('$app/state', () => import('#lib/testing/page-state.ts'));

const HUGE_BOX = `\\boxed{${'\\rule{40em}{1em}'.repeat(40)}}`;
const LONG_SUM = Array.from({ length: 30 }, (_, index) => `x_{${index}}^2`).join(' + ');

const nodes: Record<string, DocumentNode> = {
	article: {
		type: 'article',
		children: ['title', 'text', 'plain', 'long', 'wide', 'broken', 'matrix', 'huge', 'list']
	},
	title: {
		type: 'heading',
		content: [
			{ type: 'text', text: 'Energy ' },
			{ type: 'math', tex: 'E = mc^2' }
		]
	},
	text: {
		type: 'text',
		blocks: [
			{
				id: 'with-formula',
				type: 'paragraph',
				content: [
					{ type: 'text', text: 'Mass and energy are related by ' },
					{ type: 'math', tex: 'E = mc^2', alt: 'E equals m c squared' },
					{ type: 'text', text: ', and the speed of light ' },
					{ type: 'math', tex: 'c' },
					{ type: 'text', text: ' is constant. A small fraction ' },
					{ type: 'math', tex: '\\frac{a}{b}' },
					{ type: 'text', text: ' fits in here, unlike ' },
					{ type: 'math', tex: '\\unknown{x}' },
					{ type: 'text', text: '.' }
				]
			}
		]
	},
	plain: {
		type: 'text',
		blocks: [
			{ id: 'only-math', type: 'paragraph', content: [{ type: 'math', tex: 'c' }] },
			{ id: 'only-text', type: 'paragraph', content: [{ type: 'text', text: 'c' }] }
		]
	},
	long: {
		type: 'text',
		blocks: [{ id: 'long-math', type: 'paragraph', content: [{ type: 'math', tex: LONG_SUM }] }]
	},
	wide: {
		type: 'formula',
		tex: LONG_SUM,
		alt: 'A long sum of squares',
		caption: [
			{ type: 'text', text: 'A sum with ' },
			{ type: 'math', tex: 'n = 30' }
		]
	},
	huge: { type: 'heading', content: [{ type: 'math', tex: HUGE_BOX }] },
	list: {
		type: 'text',
		blocks: [
			{ id: 'huge-math', type: 'paragraph', content: [{ type: 'math', tex: HUGE_BOX }] },
			{
				id: 'huge-list',
				type: 'list',
				style: 'bulleted',
				items: [{ id: 'huge-item', content: [{ type: 'math', tex: HUGE_BOX }] }]
			}
		]
	},
	broken: { type: 'formula', tex: '\\frac{a' },
	matrix: {
		type: 'formula',
		tex: '\\int_0^\\infty e^{-x^2}\\,dx = \\frac{\\sqrt{\\pi}}{2} \\qquad \\begin{pmatrix} a & b \\\\ c & d \\end{pmatrix} \\quad \\sum_{i=1}^{n} \\left( \\frac{i}{2} \\right)^2'
	}
};
const documentWithFormulas: ArticleDocument = { schema: 1, root: 'article', nodes, sources: {} };

const OVERLAYS = [
	'\\smash{\\colorbox{red}{\\rule{10em}{5em}}}',
	'\\rule{6em}{0.1em}\\smash{\\llap{\\colorbox{red}{\\rule{6em}{6em}}}}',
	'\\llap{\\colorbox{red}{\\rule{40em}{40em}}}'
];
const overlayDocument: ArticleDocument = {
	schema: 1,
	root: 'article',
	nodes: {
		article: { type: 'article', children: ['title', 'inline', 'block', 'after'] },
		title: { type: 'heading', content: [{ type: 'text', text: 'Overlays' }] },
		inline: {
			type: 'text',
			blocks: OVERLAYS.map((tex, index) => ({
				id: `overlay-${index}`,
				type: 'paragraph',
				content: [
					{ type: 'text', text: 'Text before ' },
					{ type: 'math', tex },
					{ type: 'text', text: ' text after' }
				]
			}))
		},
		block: { type: 'formula', tex: `x ${OVERLAYS.join(' ')}` },
		after: {
			type: 'text',
			blocks: [{ id: 'after', type: 'paragraph', content: [{ type: 'text', text: 'Text below' }] }]
		}
	},
	sources: {}
};

async function openDocument(width: number, document: ArticleDocument = documentWithFormulas) {
	const article = createArticle(document);
	await openPage(width, ArticlePage, {
		params: { slug: article.slug },
		data: { article, versions: null, media: {}, formulas: await renderDocumentFormulas(document) }
	});
}

function measureHeight(selector: string): number {
	return query(selector).getBoundingClientRect().height;
}

function isScrollRegion(element: HTMLElement): boolean {
	return (
		element.getAttribute('role') === 'region' &&
		element.tabIndex === 0 &&
		element.scrollWidth > element.clientWidth
	);
}

function listPointsAround(box: HTMLElement): [number, number][] {
	const { left, right, top, bottom, width, height } = box.getBoundingClientRect();
	const columns = [0.1, 0.5, 0.9].map((share) => left + width * share);
	const middle = top + height / 2;
	return [
		...columns.map((x): [number, number] => [x, top - PROBE_DISTANCE]),
		...columns.map((x): [number, number] => [x, bottom + PROBE_DISTANCE]),
		[left - PROBE_DISTANCE, middle],
		[right + PROBE_DISTANCE, middle]
	];
}

describe('formulas in an article', () => {
	beforeEach(signInTestAccount);
	afterEach(closePage);

	it('shows formulas as MathML and unrenderable ones as source', async () => {
		await openDocument(1280);

		const fraction = findNode('text').querySelector('mfrac');
		expect(fraction?.namespaceURI).toBe(MATHML_NAMESPACE);
		expect(findNode('text').querySelector('math')?.getAttribute('aria-label')).toBe(
			'E equals m c squared'
		);
		expect(findNode('text').querySelector('code')?.textContent).toBe('\\unknown{x}');
		expect(findNode('broken').querySelector('pre')?.textContent).toBe('\\frac{a');
		expect(findNode('broken').querySelector('math')).toBeNull();
	});

	it('keeps the line height of text with formulas', async () => {
		await openDocument(1280);

		const [withMath, withText] = findNode('plain').querySelectorAll('p');
		expect(
			withMath.getBoundingClientRect().height - withText.getBoundingClientRect().height
		).toBeLessThanOrEqual(LINE_TOLERANCE);
	});

	it('scrolls wide formulas in their own region on narrow screens', async () => {
		await openDocument(320);

		await expect.poll(() => findNode('wide').querySelector('[role="region"]')).not.toBeNull();
		const region = findNode('wide').querySelector<HTMLElement>('[role="region"]');
		expect(region?.tabIndex).toBe(0);
		expect(region?.scrollWidth).toBeGreaterThan(region?.clientWidth ?? 0);
		expect(findNode('matrix').getBoundingClientRect().width).toBeLessThanOrEqual(320);
		const long = query('[data-node-id="long"] .inline-formula');
		await expect
			.poll(() => measureHeight('[data-node-id="long"]') > 80 || isScrollRegion(long))
			.toBe(true);
		expect(globalThis.document.documentElement.scrollWidth).toBeLessThanOrEqual(320);
	});

	it('scrolls only inline formulas that do not fit in their own labelled region', async () => {
		await openDocument(320);

		const huge = findNode('list').querySelectorAll<HTMLElement>('.inline-formula');
		await expect.poll(() => Array.from(huge).every(isScrollRegion)).toBe(true);
		expect(huge[0].getAttribute('aria-label')).toBe(m.reader_formula());
		expect(findNode('text').querySelector('[role="region"]')).toBeNull();
		expect(findNode('text').querySelector('[tabindex]')).toBeNull();
	});

	it.each([320, 1280])('paints formulas only inside their own box at %i pixels', async (width) => {
		await openDocument(width, overlayDocument);

		const boxes = [
			...findNode('inline').querySelectorAll<HTMLElement>('.inline-formula'),
			query('[data-node-id="block"] .formula-scroller')
		];
		expect(boxes).toHaveLength(OVERLAYS.length + 1);
		for (const box of boxes) {
			for (const [x, y] of listPointsAround(box)) {
				expect(box.contains(globalThis.document.elementFromPoint(x, y))).toBe(false);
			}
		}
	});

	it.each([320, 1280])('never widens the page at %i pixels', async (width) => {
		await openDocument(width);

		expect(findNode('list').querySelectorAll('math')).toHaveLength(2);
		expect(globalThis.document.documentElement.scrollWidth).toBeLessThanOrEqual(width);
		for (const math of findNode('list').querySelectorAll('math')) {
			expect(math.parentElement?.getBoundingClientRect().right).toBeLessThanOrEqual(width);
		}
	});
});
