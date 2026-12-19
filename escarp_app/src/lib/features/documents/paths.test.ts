// SPDX-License-Identifier: AGPL-3.0-only

import { render } from 'svelte/server';
import { describe, expect, it } from 'vitest';
import leafShapes from '#lib/fixtures/documents/leaf-shapes.json';
import ArticleDocumentView from '../reader/ArticleDocument.svelte';
import { formatPathData, resolvePath } from './paths.ts';
import type { DocumentNode } from './types.ts';

const PATH: DocumentNode = {
	type: 'path',
	width: 10,
	height: 10,
	points: [
		{ x: 0, y: 0, out: { x: 2, y: 3 } },
		{ x: 10, y: 10 }
	]
};

describe('paths', () => {
	it('formats lines, curves and closing segments', () => {
		const points = [
			{ x: 0, y: 0 },
			{ x: 10, y: 0, out: { x: 5, y: 0 } },
			{ x: 10, y: 10, in: { x: 5, y: 0 } }
		];

		expect(formatPathData(points, false)).toBe('M0 0L10 0C15 0 15 10 10 10');
		expect(formatPathData(points, true)).toBe('M0 0L10 0C15 0 15 10 10 10L0 0Z');
	});

	it.each([
		['markup instead of points', { points: 'M0 0"/><script>' }],
		['a single point', { points: [{ x: 0, y: 0 }] }],
		[
			'text coordinates',
			{
				points: [
					{ x: '0"', y: 0 },
					{ x: 1, y: 1 }
				]
			}
		],
		[
			'invalid handles',
			{
				points: [
					{ x: 0, y: 0, out: { x: null, y: 0 } },
					{ x: 1, y: 1 }
				]
			}
		],
		[
			'huge coordinates',
			{
				points: [
					{ x: 1e9, y: 0 },
					{ x: 1, y: 1 }
				]
			}
		],
		['too many points', { points: Array.from({ length: 2001 }, () => ({ x: 0, y: 0 })) }],
		['an empty box', { width: 0 }]
	])('ignores paths with %s', (_, fields) => {
		expect(resolvePath({ ...PATH, ...fields })).toBeUndefined();
	});

	it('drops unsafe paints and fills of open paths', () => {
		const stroke = { color: 'url(https://example.org)', width: 2 };

		expect(resolvePath({ ...PATH, stroke, fill: '#ff0000' })).toMatchObject({
			stroke: undefined,
			fill: undefined
		});
	});

	it('renders drawings as scalable vectors with accessible descriptions', () => {
		const { body } = render(ArticleDocumentView, {
			props: { document: leafShapes, resolveMedia: () => undefined }
		});

		expect(body.match(/<svg[^>]*viewBox="0 0 200 120"[^>]*>/)?.[0]).toMatch(
			/role="img"[^>]*aria-label="Outline of an elliptic leaf"/
		);
		expect(body).toContain('fill="#4d7c0f80"');
		expect(body.match(/class="frame frame-path[^>]*aria-hidden="true"/g)).toHaveLength(2);
		expect(body).toContain('d="M0 6C80 -6 240 18 320 6"');
	});
});
