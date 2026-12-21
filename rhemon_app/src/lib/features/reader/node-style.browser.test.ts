// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { page } from 'vitest/browser';
import type {
	ArticleDocument,
	DocumentNode,
	Frame,
	NodeStyle,
	ShapeKind
} from '#lib/features/documents/types.ts';
import { SHAPE_KINDS } from '#lib/features/documents/shapes.ts';
import type { DocumentMedia } from '#lib/features/media/document-media.ts';
import {
	closePage,
	createArticle,
	findNode,
	openPage,
	query,
	signInTestAccount
} from '#lib/testing/page-harness.ts';
import ArticlePage from '../../../routes/articles/[[language=content_language]]/[slug]/+page.svelte';

const WIDE = 1280;
const COMPACT = 320;
const MEDIA = '0198f2d0-0000-7000-8000-00000000000a';

vi.mock('$app/state', () => import('#lib/testing/page-state.ts'));

function createPicture(): string {
	const canvas = document.createElement('canvas');
	canvas.width = 120;
	canvas.height = 80;
	const context = canvas.getContext('2d');
	if (!context) throw new Error('No canvas context');
	context.fillStyle = '#0f766e';
	context.fillRect(0, 0, 120, 80);
	context.fillStyle = '#fde68a';
	context.arc(40, 40, 24, 0, 2 * Math.PI);
	context.fill();
	return canvas.toDataURL();
}

function resolveTestMedia(): DocumentMedia {
	return {
		[MEDIA]: {
			status: 'available',
			media: {
				src: createPicture(),
				width: 120,
				height: 80,
				credit: { author: 'Ada Sands', license: 'CC BY 4.0' }
			}
		}
	};
}

function at(x: number, y: number, width: number, height: number, z = 1): { wide: Frame } {
	return { wide: { x, y, width, height, z } };
}

function createText(text: string, style: NodeStyle, frames: { wide: Frame }): DocumentNode {
	return {
		type: 'text',
		blocks: [
			{
				id: `${text}-block`,
				type: 'paragraph',
				content: [
					{ type: 'text', text: `${text} ` },
					{
						type: 'text',
						text: 'with a link',
						marks: [{ type: 'link', href: 'https://rhemon.example/' }]
					}
				]
			},
			{
				id: `${text}-second`,
				type: 'paragraph',
				content: [{ type: 'text', text: 'Second paragraph.' }]
			}
		],
		style,
		frames
	};
}

function createShape(shape: ShapeKind, index: number, style?: NodeStyle): DocumentNode {
	const column = index % 8;
	const row = Math.floor(index / 8);
	return {
		type: 'shape',
		shape,
		fill: '#c2410c',
		frames: at(60 + column * 135, 700 + row * 130, 110, 100),
		...(style ? { style } : {})
	};
}

const OUTLINED: NodeStyle = {
	background: {
		gradient: {
			type: 'linear',
			angle: 45,
			stops: [
				{ color: '#1d4ed8', position: 0 },
				{ color: '#22d3ee', position: 1 }
			]
		}
	},
	border: { color: '#0f172a', width: 6 },
	shadows: [{ x: 6, y: 8, blur: 12, color: '#00000080' }]
};

function createDocument(background?: NodeStyle): ArticleDocument {
	const nodes: Record<string, DocumentNode> = {
		title: {
			type: 'heading',
			content: [{ type: 'text', text: 'Styled strata' }],
			style: {
				typography: { font: 'serif', size: 120, weight: 700, color: '#7c2d12', align: 'center' }
			},
			frames: at(60, 40, 1080, 140)
		},
		dark: createText(
			'Dark box',
			{
				background: { color: '#111827' },
				border: { color: '#f59e0b', width: 4, line: 'dashed' },
				radius: 24,
				padding: 24,
				shadows: [{ x: 0, y: 12, blur: 24, spread: 2, color: '#00000059' }]
			},
			at(60, 220, 340, 160)
		),
		radial: createText(
			'Radial',
			{
				typography: {
					font: 'mono',
					size: 20,
					lineHeight: 1.4,
					letterSpacing: 0.05,
					paragraphSpacing: 40
				},
				background: {
					gradient: {
						type: 'radial',
						x: 0.2,
						y: 0.2,
						radius: 1,
						stops: [
							{ color: '#fef3c7', position: 0 },
							{ color: '#fdba74', position: 1 }
						]
					}
				},
				padding: 20
			},
			at(430, 220, 340, 200)
		),
		pictured: createText(
			'Pictured',
			{
				background: {
					color: '#ffffff',
					image: { media: MEDIA, fit: 'cover', x: 0.3, opacity: 0.6 }
				},
				padding: 20,
				radius: 60
			},
			at(800, 220, 340, 200)
		),
		tiled: createText(
			'Tiled',
			{
				background: { image: { media: MEDIA, fit: 'tile', scale: 0.4 } },
				border: { color: '#0f766e', width: 3, line: 'dotted' }
			},
			at(60, 460, 340, 160)
		),
		photo: {
			type: 'figure',
			media: MEDIA,
			alt: 'Yellow disc',
			caption: [{ type: 'text', text: 'Caption' }],
			style: {
				border: { color: '#1d4ed8', width: 6 },
				radius: 30,
				shadows: [{ x: 0, y: 6, blur: 12, color: '#00000080' }]
			},
			frames: at(430, 460, 300, 200)
		},
		facts: {
			type: 'facts',
			entries: [
				{
					id: 'f1',
					label: [{ type: 'text', text: 'Age' }],
					value: [{ type: 'text', text: '70 Ma' }]
				},
				{
					id: 'f2',
					label: [{ type: 'text', text: 'Rock' }],
					value: [{ type: 'text', text: 'Basalt' }]
				}
			],
			style: { background: { color: '#1e3a8a' }, typography: { size: 18 } },
			frames: at(800, 460, 340, 120)
		},
		...Object.fromEntries(
			SHAPE_KINDS.map((shape, index) => [
				`shape-${shape}`,
				createShape(shape, index, {
					...OUTLINED,
					...(shape === 'rectangle' ? { radius: 20 } : {}),
					border: {
						color: '#0f172a',
						width: 6,
						...(index % 3 === 1 ? { line: 'dashed' as const } : {}),
						...(index % 3 === 2 ? { line: 'dotted' as const } : {})
					}
				})
			])
		),
		drawing: {
			type: 'path',
			width: 200,
			height: 60,
			points: [
				{ x: 0, y: 30, out: { x: 60, y: -60 } },
				{ x: 200, y: 30, in: { x: -60, y: 60 } }
			],
			stroke: { color: '#365314', width: 8 },
			style: { shadows: [{ x: 4, y: 6, blur: 6, color: '#000000a0' }] },
			frames: at(60, 980, 200, 60)
		}
	};
	return {
		schema: 1,
		root: 'article',
		nodes: {
			article: {
				type: 'article',
				children: Object.keys(nodes),
				layouts: { wide: { mode: 'free', width: 1200, height: 1080 } },
				...(background ? { style: background } : {})
			},
			...nodes
		},
		sources: {}
	};
}

async function openDocument(width: number, content: ArticleDocument): Promise<void> {
	const article = createArticle(content);
	await openPage(width, ArticlePage, {
		params: { slug: article.slug },
		data: { article, versions: null, media: resolveTestMedia(), formulas: new Map() }
	});
}

beforeEach(signInTestAccount);

afterEach(closePage);

function readStyles(element: Element | null): CSSStyleDeclaration {
	if (!element) throw new Error('Element is missing');
	return getComputedStyle(element);
}

const PATTERN: NodeStyle = {
	background: { color: '#fff7ed', image: { media: MEDIA, fit: 'tile', opacity: 0.15 } }
};

describe('node styles', () => {
	it('draws typography, boxes and shapes on a free canvas', async () => {
		await openDocument(WIDE, createDocument(PATTERN));

		const title = readStyles(findNode('title').querySelector('.heading'));
		expect(title.color).toBe('rgb(124, 45, 18)');
		expect(title.textAlign).toBe('center');
		expect(title.fontWeight).toBe('700');

		const dark = readStyles(findNode('dark'));
		expect(dark.backgroundColor).toBe('rgb(17, 24, 39)');
		expect(dark.boxShadow).not.toBe('none');
		expect(readStyles(findNode('photo')).boxShadow).toBe('none');
		expect(readStyles(findNode('photo').querySelector('figure > img')).borderStyle).toBe('solid');
		for (const shape of SHAPE_KINDS) {
			expect(findNode(`shape-${shape}`).querySelector('.shape')).not.toBeNull();
		}
	});

	it('keeps text readable on dark and light boxes in both themes', async () => {
		await openDocument(WIDE, createDocument());

		for (const theme of ['light', 'dark']) {
			document.documentElement.dataset.theme = theme;
			expect(readStyles(findNode('dark').querySelector('p')).color).toBe('rgb(240, 242, 244)');
			expect(readStyles(findNode('radial').querySelector('p')).color).toBe('rgb(22, 27, 34)');
		}
		delete document.documentElement.dataset.theme;
	});

	it('wraps large text instead of overflowing a narrow page', async () => {
		await openDocument(COMPACT, createDocument(PATTERN));

		expect(document.documentElement.scrollWidth).toBeLessThanOrEqual(COMPACT);
		const heading = query('[data-node-id="title"] .heading');
		expect(heading.scrollWidth).toBeLessThanOrEqual(heading.clientWidth);
	});

	it('drops the design in reader view but keeps the image credits', async () => {
		await openDocument(WIDE, createDocument(PATTERN));
		await page.getByRole('button', { name: 'Reader view' }).click();

		await vi.waitFor(() => {
			expect(readStyles(findNode('dark')).backgroundColor).toBe('rgba(0, 0, 0, 0)');
		});
		expect(readStyles(findNode('title').querySelector('.heading')).color).not.toBe(
			'rgb(124, 45, 18)'
		);
		expect(readStyles(query('.canvas > .paint')).display).toBe('none');
		expect(query('.background-credits').textContent).toContain('Ada Sands');
	});
});
