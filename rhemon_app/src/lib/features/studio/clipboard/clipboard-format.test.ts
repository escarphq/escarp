// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { FIXTURES, listArticleMembers, measureCanvas } from './clipboard-fixtures.ts';
import { MAX_CLIPBOARD_LENGTH, parseClipboard, serializeClipboard } from './clipboard-format.ts';
import { copyElements } from './copy-elements.ts';

const MEDIA = '019b2222-2222-7222-8222-222222222222';

const frame = { x: 0, y: 0, width: 100, height: 100, z: 0 };
const shape = { type: 'shape', shape: 'rectangle', fill: '#112233' };

type Payload = Record<string, unknown>;

function createPayload(changes: Payload = {}): Payload {
	return {
		format: 'rhemon-elements',
		version: 1,
		origin: 'article',
		roots: ['root'],
		nodes: { root: shape },
		sources: {},
		arrangements: { wide: { width: 1200, frames: { root: frame } } },
		...changes
	};
}

function accepts(payload: unknown): boolean {
	return parseClipboard(JSON.stringify(payload)) !== undefined;
}

function acceptsNode(node: unknown, others: Payload = {}): boolean {
	return accepts(createPayload({ nodes: { root: node, ...others } }));
}

const textWith = (...content: unknown[]) => ({
	type: 'text',
	blocks: [{ type: 'paragraph', id: 'block', content }]
});

const markedText = (...marks: unknown[]) => textWith({ type: 'text', text: 'a', marks });

describe('parseClipboard', () => {
	it.each(Object.entries(FIXTURES))('reads back what was copied from %s', (_, document) => {
		const copied = copyElements(document, listArticleMembers(document), measureCanvas(document));
		if (!copied || copied === 'too-large') throw new Error('Nothing was copied');
		expect(parseClipboard(serializeClipboard(copied.content))).toEqual(copied.content);
	});

	it('accepts a minimal payload', () => {
		expect(accepts(createPayload())).toBe(true);
	});

	it.each([
		['no JSON', '<b>text</b>'],
		['a list', '[]'],
		['null', 'null'],
		['an empty text', ''],
		['deep nesting', '['.repeat(1000) + ']'.repeat(1000)],
		['an oversized text', JSON.stringify(createPayload()).padEnd(MAX_CLIPBOARD_LENGTH + 1)]
	])('refuses %s', (_, text) => {
		expect(parseClipboard(text)).toBeUndefined();
	});

	it.each<[string, Payload]>([
		['another format', { format: 'other' }],
		['another version', { version: 2 }],
		['unknown fields', { html: '<img src=x onerror=alert(1)>' }],
		['a missing origin', { origin: undefined }],
		['no roots', { roots: [] }],
		['missing roots', { roots: ['other'] }],
		['repeated roots', { roots: ['root', 'root'] }],
		['unreachable nodes', { nodes: { root: shape, other: shape } }],
		['missing arrangements', { arrangements: {} }],
		['incomplete arrangements', { arrangements: { wide: { width: 1200, frames: {} } } }],
		['unknown breakpoints', { arrangements: { huge: { width: 1, frames: { root: frame } } } }],
		[
			'frames out of range',
			{ arrangements: { wide: { width: 1200, frames: { root: { ...frame, x: 1e9 } } } } }
		],
		['sources without a title', { sources: { source: { csl: { type: 'book' } } } }],
		['removed sources', { sources: { source: { redacted: true } } }],
		[
			'oversized sources',
			{ sources: { source: { csl: { type: 'book', title: 'a'.repeat(70_000) } } } }
		]
	])('refuses %s', (_, changes) => {
		expect(accepts(createPayload(changes))).toBe(false);
	});

	it('refuses keys that reach into prototypes', () => {
		const text = JSON.stringify(createPayload());
		const polluted = text.replace('"sources":{}', '"sources":{"__proto__":{"csl":{}}}');
		const nested = { csl: { type: 'book', title: 'A', constructor: { prototype: {} } } };

		expect(polluted).not.toBe(text);
		expect(parseClipboard(polluted)).toBeUndefined();
		expect(accepts(createPayload({ sources: { source: nested } }))).toBe(false);
	});

	it.each<[string, unknown]>([
		['unknown types', { type: 'widget' }],
		['document containers', { type: 'section', children: [] }],
		['removed elements', { type: 'redacted' }],
		['inherited type names', { type: 'toString' }],
		['unknown fields', { ...shape, onclick: 'alert(1)' }],
		['broken colors', { ...shape, fill: 'url(javascript:alert(1))' }],
		['unknown shapes', { ...shape, shape: 'constructor' }],
		['frames on roots', { ...shape, frames: { wide: frame } }],
		['script links', markedText({ type: 'link', href: 'javascript:alert(1)' })],
		['repeated marks', markedText({ type: 'strong' }, { type: 'strong' })],
		['control characters', textWith({ type: 'text', text: 'a\u0007' })],
		['null characters', { type: 'formula', tex: '\u0000' }],
		['unknown inlines', textWith({ type: 'html', html: '<script></script>' })],
		['texts without blocks', { type: 'text', blocks: [] }],
		['media paths', { type: 'figure', media: '../../secret', alt: '' }],
		['media in capitals', { type: 'figure', media: MEDIA.toUpperCase(), alt: '' }],
		[
			'background addresses',
			{
				type: 'group',
				children: [],
				style: { background: { image: { media: 'https://example.org', fit: 'cover' } } }
			}
		],
		[
			'uneven tables',
			{
				type: 'table',
				columns: [{}, {}],
				rows: [{ cells: [{ id: 'cell', content: [] }] }]
			}
		],
		[
			'uneven charts',
			{
				type: 'chart',
				chart: 'bar',
				title: 'A',
				categories: ['A', 'B'],
				series: [{ name: 'A', values: [1] }]
			}
		],
		['paths with one point', { type: 'path', width: 10, height: 10, points: [{ x: 0, y: 0 }] }]
	])('refuses %s', (_, node) => {
		expect(acceptsNode(node)).toBe(false);
	});

	it('accepts only groups whose children exist and are placed by the group', () => {
		const layouts = { wide: { mode: 'free', width: 200, height: 200 } };
		const flowing = { type: 'group', children: ['child'] };
		const placing = { ...flowing, layouts };
		const placed = { ...shape, frames: { wide: frame } };

		expect(acceptsNode(flowing, { child: shape })).toBe(true);
		expect(acceptsNode(placing, { child: placed })).toBe(true);
		expect(acceptsNode({ ...flowing, children: ['root'] })).toBe(false);
		expect(acceptsNode(flowing)).toBe(false);
		expect(acceptsNode(placing, { child: shape })).toBe(false);
		expect(acceptsNode(flowing, { child: placed })).toBe(false);
		expect(acceptsNode(flowing, { child: { type: 'heading', content: [] } })).toBe(false);
	});

	it.each(['elsewhere', 'root', 'line'])('refuses a connector from root to %s', (to) => {
		const line = {
			type: 'connector',
			from: { node: 'root' },
			to: { node: to },
			stroke: { color: '#000000', width: 1 }
		};
		const payload = createPayload({ roots: ['root', 'line'], nodes: { root: shape, line } });
		expect(accepts(payload)).toBe(false);
	});
});
