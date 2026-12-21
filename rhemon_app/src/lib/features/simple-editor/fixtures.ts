// SPDX-License-Identifier: AGPL-3.0-only

import type {
	ArticleDocument,
	DocumentNode,
	Frames,
	Inline,
	NodeId
} from '#lib/features/documents/types.ts';

export function text(value: string): Inline[] {
	return [{ type: 'text', text: value }];
}

export function heading(value: string, frames?: Frames): DocumentNode {
	return { type: 'heading', content: value === '' ? [] : text(value), ...(frames && { frames }) };
}

export function paragraphs(id: NodeId, ...values: string[]): DocumentNode {
	return {
		type: 'text',
		blocks: values.map((value, index) => ({
			id: `${id}-block-${index}`,
			type: 'paragraph',
			content: value === '' ? [] : text(value)
		}))
	};
}

export function section(...children: NodeId[]): DocumentNode {
	return { type: 'section', children };
}

export function article(
	children: NodeId[],
	nodes: Record<NodeId, DocumentNode>,
	fields: Record<string, unknown> = {}
): ArticleDocument {
	return {
		schema: 1,
		root: 'article',
		nodes: { article: { type: 'article', children, ...fields }, ...nodes },
		sources: {}
	};
}

export function createCounter(prefix = 'new'): () => string {
	let next = 1;
	return () => `${prefix}-${next++}`;
}

export function createFlowArticle(): ArticleDocument {
	return article(['title', 'lead', 'origin', 'use'], {
		title: heading('Granite'),
		lead: paragraphs('lead', 'Granite is a rock.', 'It is hard.', 'It is common.'),
		origin: section('origin-heading', 'origin-text', 'depth', 'age'),
		'origin-heading': heading('Origin'),
		'origin-text': paragraphs('origin-text', 'It forms from magma.'),
		depth: section('depth-heading', 'depth-text'),
		'depth-heading': heading('Depth'),
		'depth-text': paragraphs('depth-text', 'It cools slowly.'),
		age: section('age-heading', 'age-text'),
		'age-heading': heading('Age'),
		'age-text': paragraphs('age-text', 'Some of it is old.'),
		use: section('use-heading', 'use-text'),
		'use-heading': heading('Use'),
		'use-text': paragraphs('use-text', 'People build with it.')
	});
}

function frameAt(y: number, z: number): Frames {
	return { wide: { x: 0, y, width: 400, height: 80, z } };
}

export function createRichArticle(media: string): ArticleDocument {
	const document = article(['title', 'lead', 'facts', 'picture', 'badge', 'mystery', 'origin'], {
		title: heading('Granite'),
		lead: {
			type: 'text',
			blocks: [
				{
					id: 'lead-block',
					type: 'paragraph',
					content: [
						{ type: 'text', text: 'Granite is a ' },
						{ type: 'text', text: 'hard', marks: [{ type: 'strong' }] },
						{ type: 'text', text: ' rock' },
						{ type: 'citation', id: 'lead-citation', sources: ['book'] },
						{ type: 'text', text: ' ' },
						{ type: 'sparkle', glow: 3 },
						{ type: 'text', text: '.' }
					]
				},
				{
					id: 'lead-list',
					type: 'list',
					ordered: false,
					items: [
						{ id: 'item-1', content: text('Quartz') },
						{ id: 'item-2', content: text('Feldspar') }
					]
				}
			]
		},
		facts: {
			type: 'facts',
			entries: [
				{ id: 'fact-1', label: text('Class'), value: text('Igneous rock') },
				{ id: 'fact-2', label: text('Density'), value: text('2.7 g/cm³') }
			]
		},
		picture: { type: 'figure', media, alt: 'A block of granite', caption: text('A block.') },
		badge: { type: 'shape', shape: 'ellipse', fill: '#ff0000' },
		mystery: { type: 'hologram', depth: 4 },
		origin: section('origin-heading', 'origin-text'),
		'origin-heading': heading('Origin'),
		'origin-text': paragraphs('origin-text', 'It forms from magma.')
	});
	return {
		...document,
		sources: {
			book: {
				csl: {
					type: 'book',
					title: 'Rocks of the world',
					author: [{ family: 'Stein', given: 'Ada' }],
					issued: { 'date-parts': [[2020]] }
				}
			},
			page: { csl: { type: 'webpage', title: 'Granite today', URL: 'https://example.org/granite' } }
		}
	};
}

export function createDesignedArticle(): ArticleDocument {
	return article(
		['title', 'lead', 'badge'],
		{
			title: heading('Granite', frameAt(0, 0)),
			lead: { ...paragraphs('lead', 'Granite is a rock.'), frames: frameAt(100, 1) },
			badge: { type: 'shape', shape: 'ellipse', fill: '#ff0000', frames: frameAt(200, 2) }
		},
		{ layouts: { wide: { mode: 'free', width: 1000, height: 600 } } }
	);
}
