// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import {
	findCitableSource,
	isRedactedSource,
	listUncitedSources,
	numberCitedSources
} from './citations.ts';
import { buildDocumentTree, listReadingOrder } from './tree.ts';
import type { ArticleDocument, Inline } from './types.ts';

function cite(...sources: string[]): Inline {
	return { type: 'citation', id: sources.join('-'), sources };
}

function numberSources(document: ArticleDocument) {
	return numberCitedSources(document, listReadingOrder(document, buildDocumentTree(document)));
}

const SOURCES = Object.fromEntries(
	['alpha', 'beta', 'gamma', 'delta', 'epsilon', 'zeta', 'unused'].map((id) => [
		id,
		{ csl: { title: id } }
	])
);

describe('numberCitedSources', () => {
	it('numbers sources by their first citation in reading order', () => {
		const document: ArticleDocument = {
			schema: 1,
			root: 'article',
			sources: SOURCES,
			nodes: {
				article: { type: 'article', children: ['title', 'facts', 'lead', 'figure', 'section'] },
				title: { type: 'heading', content: [{ type: 'text', text: 'Title' }, cite('gamma')] },
				facts: {
					type: 'facts',
					entries: [{ id: 'entry', label: [cite('delta')], value: [cite('alpha', 'epsilon')] }]
				},
				lead: {
					type: 'text',
					blocks: [
						{ id: 'paragraph', type: 'paragraph', content: [cite('alpha'), cite('beta')] },
						{
							id: 'list',
							type: 'list',
							ordered: false,
							items: [{ id: 'item', content: [cite('zeta', 'gamma')] }]
						}
					]
				},
				figure: { type: 'figure', media: 'asset', alt: '', caption: [cite('beta', 'missing')] },
				section: { type: 'section', children: ['section-heading'] },
				'section-heading': { type: 'heading', content: [cite('delta')] }
			}
		};

		const numbers = numberSources(document);

		expect([...numbers]).toEqual([
			['gamma', 1],
			['delta', 2],
			['alpha', 3],
			['epsilon', 4],
			['beta', 5],
			['zeta', 6]
		]);
		expect(listUncitedSources(document, numbers)).toEqual(['unused']);
	});

	it('ignores citations inside shapes, unknown blocks and unknown inlines', () => {
		const document: ArticleDocument = {
			schema: 1,
			root: 'article',
			sources: SOURCES,
			nodes: {
				article: { type: 'article', children: ['title', 'text'] },
				title: { type: 'heading', content: [{ type: 'footnote', citation: cite('alpha') }] },
				text: {
					type: 'text',
					blocks: [
						{ id: 'verse', type: 'verse', content: [cite('beta')] },
						{ id: 'paragraph', type: 'paragraph', content: [cite('gamma')] }
					]
				}
			}
		};

		expect([...numberSources(document)]).toEqual([['gamma', 1]]);
	});
});

describe('redacted sources', () => {
	const document: ArticleDocument = {
		schema: 1,
		root: 'article',
		nodes: { article: { type: 'article', children: [] } },
		sources: {
			plain: { csl: { title: 'Public' } },
			removed: { redacted: true },
			poisoned: { redacted: true, csl: { title: 'Secret' } }
		}
	};

	it('never exposes the csl of a redacted source', () => {
		expect(findCitableSource(document, 'plain')?.csl.title).toBe('Public');
		expect(findCitableSource(document, 'removed')).toBeUndefined();
		expect(findCitableSource(document, 'poisoned')).toBeUndefined();
	});

	it('recognizes redacted sources', () => {
		expect(isRedactedSource(document, 'removed')).toBe(true);
		expect(isRedactedSource(document, 'poisoned')).toBe(true);
		expect(isRedactedSource(document, 'plain')).toBe(false);
		expect(isRedactedSource(document, 'missing')).toBe(false);
		expect(isRedactedSource(document, 'constructor')).toBe(false);
	});
});
