// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { renderFormula } from '#lib/features/formulas/render-formula.ts';
import type { ArticleDocument, DocumentNode } from '#lib/features/documents/types.ts';
import { createMedia } from '../media/fake-media.ts';
import { createMediaEntry, type MediaEntry } from '../media/media-state.ts';
import {
	checkDocument,
	countDiagnostics,
	highestSeverity,
	summarizeDiagnostics
} from './diagnostics.ts';

const WIDE_LAYOUT = { mode: 'free', width: 1200, height: 800 };

function frame(x: number, y: number, width = 100, height = 100) {
	return { wide: { x, y, width, height, z: 0 } };
}

function text(value: string) {
	return [{ type: 'text', text: value }];
}

function createDocument(
	nodes: Record<string, DocumentNode> = {},
	options: { layouts?: Record<string, unknown>; sources?: ArticleDocument['sources'] } = {}
): ArticleDocument {
	return {
		schema: 1,
		root: 'article',
		nodes: {
			article: {
				type: 'article',
				children: ['title', 'body', ...Object.keys(nodes)],
				layouts: options.layouts ?? { wide: WIDE_LAYOUT }
			},
			title: { type: 'heading', content: text('Granite'), frames: frame(0, 0) },
			body: {
				type: 'text',
				blocks: [
					{
						id: 'paragraph',
						type: 'paragraph',
						content: [...text('Rock'), { type: 'citation', id: 'c', sources: ['cited'] }]
					}
				],
				frames: frame(0, 120)
			},
			...nodes
		},
		sources: options.sources ?? { cited: { csl: { title: 'Rocks' } } }
	};
}

describe('chart checks', () => {
	function checkChart(fields: Record<string, unknown>) {
		const chart = {
			type: 'chart',
			chart: 'bar',
			title: 'Rainfall',
			description: 'Rising',
			categories: ['2020'],
			series: [{ name: '', values: [1] }],
			caption: [{ type: 'citation', id: 'chart-citation', sources: ['cited'] }],
			frames: frame(0, 300),
			...fields
		};
		return checkDocument(createDocument({ chart })).map(({ id, severity }) => [id, severity]);
	}

	it('accepts a complete chart', () => {
		expect(checkChart({})).toEqual([]);
	});

	it('reports an empty chart without asking for its source yet', () => {
		expect(checkChart({ title: '', categories: [], series: [], caption: undefined })).toEqual([
			['chart-title:chart', 'error'],
			['chart-noData:chart', 'error']
		]);
	});

	it('reports data a pie cannot show', () => {
		expect(checkChart({ chart: 'pie', series: [{ name: '', values: [-1] }] })).toEqual([
			['chart-pieNegative:chart', 'error']
		]);
	});

	it('asks for the source and a description', () => {
		expect(checkChart({ caption: text('Source: survey'), description: undefined })).toEqual([
			['chart-source:chart', 'warning'],
			['chart-description:chart', 'info']
		]);
	});
});

describe('checkDocument', () => {
	it('reports nothing for a complete document', () => {
		expect(checkDocument(createDocument())).toEqual([]);
	});

	it('requires alternative text unless a figure is decorative', () => {
		const document = createDocument({
			photo: { type: 'figure', media: 'm', alt: ' ', frames: frame(0, 300) },
			ornament: { type: 'figure', media: 'm', alt: '', decorative: true, frames: frame(0, 400) }
		});
		expect(checkDocument(document)).toEqual([
			{
				id: 'missing-alt:photo',
				severity: 'error',
				nodeId: 'photo',
				message: 'Image has no alternative text.'
			}
		]);
	});

	it('flags an empty title, empty headings and empty text', () => {
		const document = createDocument({
			section: { type: 'section', children: ['heading', 'empty', 'list'] },
			heading: { type: 'heading', content: [], frames: frame(0, 300) },
			empty: {
				type: 'text',
				blocks: [{ id: 'p', type: 'paragraph', content: text('  ') }],
				frames: frame(0, 400)
			},
			list: {
				type: 'text',
				blocks: [{ id: 'l', type: 'list', ordered: false, items: [{ id: 'i', content: [] }] }],
				frames: frame(0, 500)
			}
		});
		document.nodes.title = { ...document.nodes.title, content: [] };
		const found = checkDocument(document).map(({ id, severity }) => [id, severity]);
		expect(found).toEqual([
			['empty-title:title', 'error'],
			['empty-heading:heading', 'warning'],
			['empty-text:empty', 'warning'],
			['empty-text:list', 'warning']
		]);
	});

	it('checks formulas in blocks and in text', () => {
		const document = createDocument({
			empty: { type: 'formula', tex: ' ', alt: 'Nothing', frames: frame(0, 0) },
			broken: { type: 'formula', tex: '\\frac{a', alt: 'A fraction', frames: frame(0, 0) },
			plain: { type: 'formula', tex: 'x', frames: frame(0, 0) },
			complete: { type: 'formula', tex: 'x', alt: 'x', frames: frame(0, 0) },
			inline: {
				type: 'text',
				blocks: [
					{
						id: 'inline-paragraph',
						type: 'paragraph',
						content: [
							{ type: 'math', tex: 'x' },
							{ type: 'math', tex: '\\foo' },
							{ type: 'math', tex: '\\bar' }
						]
					}
				],
				frames: frame(0, 0)
			}
		});

		const found = checkDocument(document, () => undefined, renderFormula);
		expect(found.map(({ id, severity }) => [id, severity])).toEqual([
			['empty-formula:empty', 'error'],
			['broken-formula:broken', 'error'],
			['broken-inline-formula:inline', 'error'],
			['missing-formula-description:plain', 'info']
		]);
	});

	it('checks tables for text, headers and a caption', () => {
		const table = (value: string, fields = {}) => ({
			type: 'table',
			columns: [{}],
			rows: [{ cells: [{ id: value, content: text(value) }] }],
			...fields
		});
		const document = createDocument({
			empty: { ...table(' '), frames: frame(0, 300) },
			rivers: {
				...table('Nile', { headerColumns: 1, caption: text('Rivers') }),
				frames: frame(0, 500)
			}
		});
		expect(checkDocument(document).map(({ id, severity }) => [id, severity])).toEqual([
			['empty-table:empty', 'warning'],
			['table-header:empty', 'info'],
			['table-caption:empty', 'info']
		]);
	});

	it('requires entries in key facts and points out empty ones', () => {
		const entry = (id: string, label: unknown[], value: unknown[]) => ({ id, label, value });
		const document = createDocument({
			none: { type: 'facts', entries: [], frames: frame(0, 300) },
			blank: {
				type: 'facts',
				entries: [entry('born', text('Born'), []), entry('blank', [], [])],
				frames: frame(0, 500)
			},
			cited: {
				type: 'facts',
				entries: [entry('cited', [], [{ type: 'citation', id: 'f', sources: ['cited'] }])],
				frames: frame(0, 700)
			}
		});
		expect(checkDocument(document).map(({ id, severity }) => [id, severity])).toEqual([
			['facts-without-entries:none', 'error'],
			['empty-fact:blank', 'warning']
		]);
	});

	it('treats text with unknown blocks as content', () => {
		const document = createDocument({
			chart: { type: 'text', blocks: [{ type: 'chart', data: [1] }], frames: frame(0, 300) }
		});
		expect(checkDocument(document)).toEqual([]);
	});

	it('reports unknown node types as preserved notes', () => {
		const document = createDocument({ timeline: { type: 'timeline', frames: frame(0, 300) } });
		expect(checkDocument(document)).toEqual([
			{
				id: 'unknown-type:timeline',
				severity: 'info',
				nodeId: 'timeline',
				message: 'Unknown element “timeline” is preserved but not editable.'
			}
		]);
	});

	it('checks frames against the canvas of each breakpoint with an own layout', () => {
		const document = createDocument({
			edge: { type: 'shape', shape: 'rectangle', fill: '#000000', frames: frame(1150, 0) },
			away: { type: 'shape', shape: 'ellipse', fill: '#000000', frames: frame(-300, 0) },
			above: { type: 'shape', shape: 'ellipse', fill: '#000000', frames: frame(10, -20) },
			loose: { type: 'shape', shape: 'ellipse', fill: '#000000' }
		});
		const found = checkDocument(document).map(({ id, severity, breakpoint }) => [
			id,
			severity,
			breakpoint
		]);
		expect(found).toEqual([
			['missing-frame:wide:loose', 'error', 'wide'],
			['past-canvas:wide:edge', 'warning', 'wide'],
			['outside-canvas:wide:away', 'warning', 'wide'],
			['past-canvas:wide:above', 'warning', 'wide']
		]);
	});

	it('accepts elements below the stored height, because the canvas grows', () => {
		const document = createDocument({
			low: { type: 'shape', shape: 'rectangle', fill: '#000000', frames: frame(10, 5000) }
		});
		expect(checkDocument(document)).toEqual([]);
	});

	it('warns about a canvas taller than the limit', () => {
		const document = createDocument({
			low: { type: 'shape', shape: 'rectangle', fill: '#000000', frames: frame(10, 60_000) }
		});
		expect(checkDocument(document)).toMatchObject([
			{
				severity: 'warning',
				message: 'Desktop canvas is taller than 50,000 px, the most Rhemon publishes.',
				breakpoint: 'wide'
			}
		]);
	});

	it('uses the rotated bounds of a frame', () => {
		const document = createDocument({
			tilted: {
				type: 'shape',
				shape: 'rectangle',
				fill: '#000000',
				frames: { wide: { x: 1080, y: 300, width: 100, height: 100, rotation: 45, z: 0 } }
			}
		});
		expect(checkDocument(document).map(({ id }) => id)).toEqual(['past-canvas:wide:tilted']);
	});

	it('skips breakpoints without an own free layout', () => {
		const document = createDocument(
			{ loose: { type: 'shape', shape: 'ellipse', fill: '#000000' } },
			{ layouts: { wide: WIDE_LAYOUT, compact: { mode: 'stack' } } }
		);
		expect(checkDocument(document).map(({ id }) => id)).toEqual(['missing-frame:wide:loose']);
	});

	it('warns about own canvases whose width falls outside their breakpoint', () => {
		const document = createDocument(
			{},
			{ layouts: { wide: { mode: 'free', width: 900, height: 800 } } }
		);
		expect(checkDocument(document)).toEqual([
			{
				id: 'canvas-width:wide',
				severity: 'warning',
				message:
					'Desktop canvas is 900 px wide, below the Desktop range (from 1024 px). It renders as Tablet.',
				breakpoint: 'wide'
			}
		]);
	});

	it('checks own medium canvases but not the scaled stage of an inherited one', () => {
		const document = createDocument(
			{},
			{ layouts: { wide: WIDE_LAYOUT, medium: { mode: 'free', width: 1100, height: 800 } } }
		);
		expect(checkDocument(document).map(({ id }) => id)).toEqual([
			'missing-frame:medium:title',
			'missing-frame:medium:body',
			'canvas-width:medium'
		]);
		expect(checkDocument(createDocument()).map(({ id }) => id)).not.toContain(
			'canvas-width:medium'
		);
	});

	it('lists sources that are never cited', () => {
		const document = createDocument(
			{},
			{
				sources: {
					cited: { csl: { title: 'Rocks' } },
					spare: { csl: { title: ' Minerals ' } },
					untitled: { csl: {} }
				}
			}
		);
		expect(checkDocument(document)).toEqual([
			{ id: 'uncited-source:spare', severity: 'info', message: '“Minerals” is never cited.' },
			{ id: 'uncited-source:untitled', severity: 'info', message: 'A source is never cited.' }
		]);
	});
});

describe('redaction markers', () => {
	it('reports no problems for markers, marker-only headings and removed sources', () => {
		const document = createDocument(
			{
				removed: { type: 'redacted', frames: frame(0, 240) },
				section: { type: 'section', children: ['sectionHeading'] },
				sectionHeading: {
					type: 'heading',
					content: [{ type: 'redaction' }],
					frames: frame(0, 360)
				},
				caption: {
					type: 'figure',
					media: 'asset',
					alt: 'A slab',
					caption: [{ type: 'redaction' }],
					frames: frame(0, 480)
				}
			},
			{
				sources: {
					cited: { csl: { title: 'Rocks' } },
					removedCited: { redacted: true },
					removedSpare: { redacted: true }
				}
			}
		);
		const body = document.nodes.body.blocks as { content: unknown[] }[];
		body[0].content.push({ type: 'citation', id: 'd', sources: ['removedCited'] });
		document.nodes.article.children = ['title', 'body', 'removed', 'section', 'caption'];
		document.nodes.section.children = ['sectionHeading'];

		expect(checkDocument(document)).toEqual([]);
	});
});

describe('media diagnostics', () => {
	it('explains images that are not ready for readers', () => {
		const entries: Record<string, MediaEntry> = {
			private: createMediaEntry(createMedia(1)),
			released: createMediaEntry(createMedia(2, { releasedAt: '2026-12-19T11:00:00Z' })),
			processing: createMediaEntry(createMedia(3, { status: 'processing' })),
			failed: createMediaEntry(createMedia(4, { status: 'failed' })),
			removed: { kind: 'removed', media: undefined },
			missing: { kind: 'missing' },
			unavailable: { kind: 'unavailable' }
		};
		const figures = Object.keys(entries).map((media, index) => [
			media,
			{ type: 'figure', media, alt: 'Granite', frames: frame(0, 300 + index) }
		]);
		const document = createDocument(Object.fromEntries(figures) as Record<string, DocumentNode>);
		const found = checkDocument(document, (id) => entries[id]);

		expect(found.map(({ id, severity }) => [id, severity])).toEqual([
			['media:failed', 'error'],
			['media:missing', 'error'],
			['media:private', 'warning'],
			['media:removed', 'warning'],
			['media:processing', 'info']
		]);
	});
});

describe('crop resolution', () => {
	const entry = createMediaEntry(createMedia(1, { releasedAt: '2026-12-19T11:00:00Z' }));

	function figure(crop: unknown, frames = frame(0, 300, 400, 225)) {
		return createDocument({
			photo: { type: 'figure', media: 'm', alt: 'Granite', crop, frames } as DocumentNode
		});
	}

	it('tells when a crop leaves clearly too few pixels for its frame', () => {
		const found = checkDocument(figure({ x: 0, y: 0, width: 0.1, height: 0.1 }), () => entry);

		expect(found.map(({ id, severity, nodeId }) => ({ id, severity, nodeId }))).toEqual([
			{ id: 'low-resolution-crop:photo', severity: 'info', nodeId: 'photo' }
		]);
		expect(found[0].message).toContain('160 × 90 pixels');
	});

	it('accepts crops with enough pixels and images without a crop', () => {
		expect(checkDocument(figure({ x: 0, y: 0, width: 0.5, height: 0.5 }), () => entry)).toEqual([]);
		expect(checkDocument(figure(undefined), () => entry)).toEqual([]);
	});
});

describe('summarizeDiagnostics', () => {
	it('counts by severity and names the highest one', () => {
		const document = createDocument({
			photo: { type: 'figure', media: 'm', alt: '', frames: frame(0, 300) },
			timeline: { type: 'timeline' },
			empty: { type: 'text', blocks: [], frames: frame(0, 400) },
			other: { type: 'text', blocks: [], frames: frame(0, 500) }
		});
		const counts = countDiagnostics(checkDocument(document));
		expect(counts).toEqual({ error: 1, warning: 2, info: 1 });
		expect(summarizeDiagnostics(counts)).toBe('1 error, 2 warnings, 1 note');
		expect(highestSeverity(counts)).toBe('error');
		expect(summarizeDiagnostics({ error: 0, warning: 0, info: 0 })).toBe('No issues');
		expect(highestSeverity({ error: 0, warning: 0, info: 0 })).toBeUndefined();
	});
});
