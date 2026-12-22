// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { applyTransaction } from '#lib/features/documents/operations.ts';
import { buildDocumentTree } from '#lib/features/documents/tree.ts';
import type {
	ArticleDocument,
	Breakpoint,
	DocumentNode,
	Frame,
	Frames,
	NodeId
} from '#lib/features/documents/types.ts';
import type { ClipboardContent } from './clipboard-content.ts';
import {
	createIds,
	findByType,
	findProblems,
	FIXTURES,
	listArticleMembers,
	measureCanvas
} from './clipboard-fixtures.ts';
import { copyElements, describeCopyBlocker, type CopiedElements } from './copy-elements.ts';
import { isRedactedSince, pasteElements, type PasteTarget } from './paste-elements.ts';
import { omitMedia } from './paste-media.ts';
import { describeAsPlainText } from './plain-text.ts';

type FixtureName = keyof typeof FIXTURES;

const { columnarJointing, granite, lakeBaikal, leafShapes, platonicSolids, redactionMarkers } =
	FIXTURES;
const FIXTURE_NAMES = Object.keys(FIXTURES) as FixtureName[];

const SOURCE = '019b1111-1111-7111-8111-111111111111';
const MEDIA = '019b2222-2222-7222-8222-222222222222';

const rectangle = { type: 'shape', shape: 'rectangle', fill: '#112233' };
const stroke = { color: '#000000', width: 2 };

function copy(document: ArticleDocument, ids: readonly NodeId[]): CopiedElements {
	const copied = copyElements(document, ids, measureCanvas(document));
	if (!copied || copied === 'too-large') throw new Error('Nothing was copied');
	return copied;
}

function paste(
	document: ArticleDocument,
	content: ClipboardContent,
	target: PasteTarget = { container: document.root, after: undefined }
) {
	const pasted = pasteElements(document, content, target, createIds());
	return { ...pasted, document: applyTransaction(document, pasted.transaction).document };
}

function readFrame(
	document: ArticleDocument,
	id: NodeId,
	breakpoint: Breakpoint = 'wide'
): Frame | undefined {
	return (document.nodes[id].frames as Frames | undefined)?.[breakpoint];
}

function createFrame(x: number, y: number, width: number, height: number, z = 0): Frame {
	return { x, y, width, height, z };
}

function createFreeLayout(width: number, height: number) {
	return { mode: 'free', width, height };
}

function createParagraph(...content: unknown[]): DocumentNode {
	return { type: 'text', blocks: [{ type: 'paragraph', id: 'block', content }] };
}

function createDocument(
	nodes: Record<NodeId, DocumentNode>,
	layouts?: Record<string, unknown>,
	sources: ArticleDocument['sources'] = {}
): ArticleDocument {
	const article = { type: 'article', children: Object.keys(nodes), ...(layouts && { layouts }) };
	return { schema: 1, root: 'article', nodes: { article, ...nodes }, sources };
}

describe('copying and pasting between the fixtures', () => {
	it.each(FIXTURE_NAMES.flatMap((from) => FIXTURE_NAMES.map((to) => [from, to] as const)))(
		'keeps a valid document from %s to %s',
		(from, to) => {
			const { content } = copy(FIXTURES[from], listArticleMembers(FIXTURES[from]));

			const pasted = paste(FIXTURES[to], content);

			expect(findProblems(pasted.document)).toEqual([]);
			expect(pasted.selected).toHaveLength(content.roots.length);
		}
	);

	it.each(FIXTURE_NAMES)('copies every element of %s on its own', (name) => {
		const document = FIXTURES[name];
		const ids = listArticleMembers(document).filter(
			(id) => document.nodes[id].type !== 'connector'
		);
		for (const id of ids) {
			const target = { container: document.root, after: id };
			const pasted = paste(document, copy(document, [id]).content, target);

			expect(findProblems(pasted.document)).toEqual([]);
			expect(pasted.document.nodes[pasted.selected[0]].type).toBe(document.nodes[id].type);
		}
	});

	it('covers every element type', () => {
		const types = Object.values(FIXTURES).flatMap((document) =>
			Object.values(copy(document, listArticleMembers(document)).content.nodes).map(
				({ type }) => type
			)
		);
		expect([...new Set(types)].sort()).toEqual([
			'chart',
			'connector',
			'facts',
			'figure',
			'formula',
			'group',
			'heading',
			'path',
			'shape',
			'table',
			'text'
		]);
	});
});

describe('what is copied', () => {
	it.each<[string, DocumentNode]>([
		['an unknown element', { type: 'hologram' }],
		['an unknown block', { type: 'text', blocks: [{ type: 'poem', id: 'poem' }] }],
		['an unknown inline', createParagraph({ type: 'spark' })],
		['an unknown mark', createParagraph({ type: 'text', text: 'a', marks: [{ type: 'glow' }] })],
		['an unknown field', { ...rectangle, shine: true }],
		['an unknown style', { ...rectangle, style: { glow: 1 } }],
		['a removed element', { type: 'redacted' }],
		['a removed passage', createParagraph({ type: 'redaction' })]
	])('refuses %s instead of losing it, also inside a group', (_, node) => {
		const document = createDocument({ node, group: { type: 'group', children: ['nested'] } });
		document.nodes.nested = node;
		const tree = buildDocumentTree(document);

		for (const id of ['node', 'group']) {
			expect(describeCopyBlocker(document, tree, [id])).toBeDefined();
			expect(copyElements(document, [id], measureCanvas(document))).toBeUndefined();
		}
	});

	it('keeps layer names and drops locks', () => {
		const shape = {
			...rectangle,
			name: 'Backdrop',
			locked: true,
			frames: { wide: createFrame(0, 0, 10, 10) }
		};
		const document = createDocument({ shape }, { wide: createFreeLayout(1200, 800) });

		const { content } = copy(document, ['shape']);
		const pasted = paste(document, content);

		const copied = pasted.document.nodes[pasted.selected[0]];
		expect(copied.name).toBe('Backdrop');
		expect(copied).not.toHaveProperty('locked');
		expect(document.nodes.shape.locked).toBe(true);
	});

	it('keeps the literal style and drops hints to presets the target lacks', () => {
		const preset = '019b3333-3333-7333-8333-333333333333';
		const style = { border: { color: '#112233', width: 2 } };
		const source = createDocument({ shape: { ...rectangle, style, stylePreset: preset } });
		source.nodes.article = {
			...source.nodes.article,
			stylePresets: [{ id: preset, name: 'Card', style }]
		};
		const { content } = copy(source, ['shape']);

		const within = paste(source, content);
		const across = paste(createDocument({}), content);

		expect(within.document.nodes[within.selected[0]].stylePreset).toBe(preset);
		const copied = across.document.nodes[across.selected[0]];
		expect(copied.style).toEqual(style);
		expect(copied).not.toHaveProperty('stylePreset');
	});

	it('never carries removed content or removed sources', () => {
		const { content, payload } = copy(redactionMarkers, listArticleMembers(redactionMarkers));

		expect(payload).not.toMatch(/"redact(ed|ion)"/);
		expect(Object.values(content.sources).every((source) => 'csl' in source)).toBe(true);
	});

	it('refuses more than the clipboard format allows', () => {
		const run = { type: 'text', text: 'a'.repeat(100_000) };
		const document = createDocument({
			text: createParagraph(...Array.from({ length: 50 }, () => run))
		});

		expect(copyElements(document, ['text'], measureCanvas(document))).toBe('too-large');
	});

	it('copies a connector only together with both ends', () => {
		const line = { type: 'connector', from: { node: 'a' }, to: { node: 'b' }, stroke };
		const document = createDocument({ a: rectangle, b: rectangle, line });

		const whole = copy(document, ['a', 'b', 'line']);
		const partial = copy(document, ['a', 'line']);
		const pasted = paste(document, whole.content);

		expect(whole.leftOutConnectors).toBe(0);
		expect(partial.content.roots).toEqual(['a']);
		expect(partial.leftOutConnectors).toBe(1);
		expect(describeCopyBlocker(document, buildDocumentTree(document), ['line'])).toBeDefined();
		const [a, b, copied] = pasted.selected;
		expect(pasted.document.nodes[copied]).toMatchObject({ from: { node: a }, to: { node: b } });
	});

	it('offers readable text to other programs', () => {
		const text = describeAsPlainText(
			copy(platonicSolids, listArticleMembers(platonicSolids)).content
		);

		expect(text).toContain('\t');
		expect(text).toContain(platonicSolids.nodes[findByType(platonicSolids, 'chart')].title);
		expect(text).toContain(platonicSolids.nodes[findByType(platonicSolids, 'formula')].tex);
		expect(text).not.toMatch(/undefined|\[object/);
	});
});

describe('sources', () => {
	const csl = { type: 'book', title: 'Rocks' };
	const text = createParagraph(
		{ type: 'text', text: 'Fact' },
		{ type: 'citation', id: 'citation', sources: [SOURCE] }
	);
	const { content } = copy(createDocument({ text }, undefined, { [SOURCE]: { csl } }), ['text']);

	function pasteWithSources(sources: ArticleDocument['sources']) {
		const { document, selected } = paste(createDocument({}, undefined, sources), content);
		const [block] = document.nodes[selected[0]].blocks as { content: { sources?: string[] }[] }[];
		return { sources: document.sources, cited: block.content[1].sources };
	}

	it('reuses a source with the same id and content', () => {
		const { sources, cited } = pasteWithSources({ [SOURCE]: { csl: { ...csl } } });
		expect(cited).toEqual([SOURCE]);
		expect(Object.keys(sources)).toEqual([SOURCE]);
	});

	it('adds a missing source under a new id', () => {
		const { sources, cited } = pasteWithSources({});
		expect(cited).not.toEqual([SOURCE]);
		expect(sources).toEqual({ [cited![0]]: { csl } });
	});

	it('adds a source under a new id when its content differs', () => {
		const changed = { csl: { ...csl, title: 'Stones' } };
		const { sources, cited } = pasteWithSources({ [SOURCE]: changed });
		expect(cited).not.toEqual([SOURCE]);
		expect(sources).toEqual({ [SOURCE]: changed, [cited![0]]: { csl } });
	});

	it('does not restore a removed source', () => {
		const { sources, cited } = pasteWithSources({ [SOURCE]: { redacted: true } });
		expect(cited).toEqual([SOURCE]);
		expect(sources).toEqual({ [SOURCE]: { redacted: true } });
	});

	function pasteTwice(sources: ArticleDocument['sources']) {
		const createId = createIds();
		const target = { container: 'article', after: undefined };
		let document = createDocument({}, undefined, sources);
		const cited: string[][] = [];
		for (let round = 0; round < 2; round += 1) {
			const pasted = pasteElements(document, content, target, createId);
			document = applyTransaction(document, pasted.transaction).document;
			const [block] = document.nodes[pasted.selected[0]].blocks as {
				content: { sources: string[] }[];
			}[];
			cited.push(block.content[1].sources);
		}
		return { sources: document.sources, cited };
	}

	it('reuses the added source when the same source is pasted twice', () => {
		const { sources, cited } = pasteTwice({});
		expect(cited[1]).toEqual(cited[0]);
		expect(sources).toEqual({ [cited[0][0]]: { csl } });
	});

	it('reuses the added source when the copied id holds a different source', () => {
		const changed = { csl: { ...csl, author: [{ family: 'Granit' }] } };
		const { sources, cited } = pasteTwice({ [SOURCE]: changed });
		expect(cited[0]).not.toEqual([SOURCE]);
		expect(cited[1]).toEqual(cited[0]);
		expect(sources).toEqual({ [SOURCE]: changed, [cited[0][0]]: { csl } });
	});

	it('never merges different sources with the same title', () => {
		const sameTitle = { csl: { ...csl, publisher: 'Stone Press' } };
		const other = '019b3333-3333-7333-8333-333333333333';
		const { sources, cited } = pasteWithSources({ [other]: sameTitle });
		expect(cited).not.toEqual([other]);
		expect(sources).toEqual({ [other]: sameTitle, [cited![0]]: { csl } });
	});

	it('reuses the oldest of several identical sources', () => {
		const older = '019b0001-0000-7000-8000-000000000001';
		const newer = '019b0002-0000-7000-8000-000000000001';
		const { cited } = pasteWithSources({ [newer]: { csl: { ...csl } }, [older]: { csl } });
		expect(cited).toEqual([older]);
	});

	it('never reuses a removed source for a source with another id', () => {
		const removed = '019b4444-4444-7444-8444-444444444444';
		const { sources, cited } = pasteWithSources({ [removed]: { redacted: true } });
		expect(cited).not.toEqual([removed]);
		expect(sources).toEqual({ [removed]: { redacted: true }, [cited![0]]: { csl } });
	});

	it('cites a source only once when two copied sources become the same', () => {
		const twin = '019b5555-5555-7555-8555-555555555555';
		const both = createParagraph({ type: 'citation', id: 'citation', sources: [SOURCE, twin] });
		const copied = copy(
			createDocument({ both }, undefined, { [SOURCE]: { csl }, [twin]: { csl: { ...csl } } }),
			['both']
		);
		const pasted = paste(createDocument({}), copied.content);
		const [block] = pasted.document.nodes[pasted.selected[0]].blocks as {
			content: { sources: string[] }[];
		}[];
		expect(block.content[0].sources).toHaveLength(1);
		expect(Object.keys(pasted.document.sources)).toHaveLength(1);
		expect(findProblems(pasted.document)).toEqual([]);
	});

	it('reports citations whose source did not travel', () => {
		const removed = createDocument({ text }, undefined, { [SOURCE]: { redacted: true } });
		const orphaned = copy(removed, ['text']);
		const pasted = paste(createDocument({}), orphaned.content);

		expect(orphaned.leftOutSources).toBe(1);
		expect(pasted.missingSources).toBe(1);
		expect(findProblems(pasted.document)).toEqual([]);
	});
});

describe('placement', () => {
	const wide = createFreeLayout(1200, 2000);

	it('moves copies aside and keeps their sizes, distances and stacking', () => {
		const document = createDocument(
			{
				a: { ...rectangle, frames: { wide: createFrame(100, 100, 200, 80, 3) } },
				b: { ...rectangle, frames: { wide: createFrame(400, 250, 60, 60, 1) } }
			},
			{ wide }
		);
		const { content } = copy(document, ['a', 'b']);

		const once = paste(document, content);
		const [a, b] = once.selected;

		expect(readFrame(once.document, a)).toEqual(createFrame(116, 116, 200, 80, 5));
		expect(readFrame(once.document, b)).toEqual(createFrame(416, 266, 60, 60, 4));
	});

	it('returns cut elements to their place, even beyond the canvas edge', () => {
		const frame = createFrame(-20, 100, 1240, 80);
		const document = createDocument({ a: { ...rectangle, frames: { wide: frame } } }, { wide });

		const pasted = paste(createDocument({}, { wide }), copy(document, ['a']).content);

		expect(readFrame(pasted.document, pasted.selected[0])).toEqual(frame);
	});

	it('places elements from another article below everything', () => {
		const text = findByType(granite, 'text');
		const original = readFrame(granite, text)!;

		const pasted = paste(platonicSolids, copy(granite, [text]).content);

		const { x, y, width, height } = readFrame(pasted.document, pasted.selected[0])!;
		const bottoms = listArticleMembers(platonicSolids).map((id) => {
			const frame = readFrame(platonicSolids, id);
			return frame ? frame.y + frame.height : 0;
		});
		expect({ x, width, height }).toEqual({
			x: original.x,
			width: original.width,
			height: original.height
		});
		expect(y).toBeGreaterThan(Math.max(...bottoms));
	});

	it('scales an arrangement that is wider than the canvas', () => {
		const document = createDocument(
			{
				a: { ...rectangle, frames: { wide: createFrame(0, 0, 400, 200) } },
				b: { ...rectangle, frames: { wide: createFrame(1200, 400, 400, 200, 1) } }
			},
			{ wide: createFreeLayout(1600, 2000) }
		);

		const pasted = paste(createDocument({}, { wide }), copy(document, ['a', 'b']).content);

		expect(pasted.selected.map((id) => readFrame(pasted.document, id))).toEqual([
			createFrame(0, 0, 300, 150),
			createFrame(900, 300, 300, 150, 1)
		]);
	});

	it('stacks texts on a narrower layout that the source does not have', () => {
		const text = createParagraph({ type: 'text', text: 'A' });
		const document = createDocument(
			{
				a: { ...text, frames: { wide: createFrame(0, 0, 600, 100) } },
				b: { ...rectangle, frames: { wide: createFrame(600, 0, 600, 100, 1) } }
			},
			{ wide }
		);
		const target = createDocument({}, { compact: createFreeLayout(348, 600), wide });

		const pasted = paste(target, copy(document, ['a', 'b']).content);

		expect(pasted.selected.map((id) => readFrame(pasted.document, id, 'compact'))).toEqual([
			createFrame(24, 24, 300, 200),
			createFrame(24, 248, 300, 50, 1)
		]);
		expect(findProblems(pasted.document)).toEqual([]);
	});

	it('writes no frames into a flow article and uses measured boxes on the way back', () => {
		const text = findByType(lakeBaikal, 'text');

		const intoFlow = paste(lakeBaikal, copy(granite, listArticleMembers(granite)).content);
		const intoFree = paste(granite, copy(lakeBaikal, [text]).content);

		for (const id of intoFlow.selected) {
			expect(intoFlow.document.nodes[id]).not.toHaveProperty('frames');
		}
		expect(readFrame(intoFree.document, intoFree.selected[0])).toMatchObject({
			width: 600,
			height: 80
		});
	});

	it('keeps headings as text inside a group and stays within its canvas', () => {
		const group = {
			type: 'group',
			children: [],
			layouts: { wide: createFreeLayout(400, 300) },
			frames: { wide: createFrame(100, 100, 400, 300) }
		};
		const { content } = copy(granite, [findByType(granite, 'heading')]);

		const pasted = paste(createDocument({ group }, { wide }), content, {
			container: 'group',
			after: undefined
		});

		const [id] = pasted.selected;
		const { x, y, width } = readFrame(pasted.document, id)!;
		expect(pasted.convertedHeadings).toBe(1);
		expect(pasted.document.nodes.group.children).toEqual([id]);
		expect(pasted.document.nodes[id]).toMatchObject({
			type: 'text',
			style: { typography: { size: 22 } }
		});
		expect(x + width).toBeLessThanOrEqual(400);
		expect(y).toBeLessThan(300);
	});
});

describe('structure', () => {
	const section = findByType(granite, 'section');
	const members = granite.nodes[section].children as NodeId[];

	it('puts elements behind the selected one in the same section', () => {
		const { content } = copy(granite, [findByType(granite, 'text')]);

		const pasted = paste(granite, content, { container: granite.root, after: members[0] });

		expect(pasted.document.nodes[section].children).toEqual([
			members[0],
			pasted.selected[0],
			...members.slice(1)
		]);
	});

	it('gives pasted headings a section of their own', () => {
		const { content } = copy(granite, [members[0]]);

		const pasted = paste(granite, content, { container: granite.root, after: members[0] });

		const siblings = pasted.document.nodes[granite.root].children as NodeId[];
		const added = siblings[siblings.indexOf(section) + 1];
		expect(pasted.document.nodes[added]).toEqual({
			type: 'section',
			children: [pasted.selected[0]]
		});
	});

	it('keeps the frames inside a copied group', () => {
		const group = findByType(columnarJointing, 'group');
		const pasted = paste(leafShapes, copy(columnarJointing, [group]).content);
		const listInnerFrames = (document: ArticleDocument, id: NodeId) =>
			(document.nodes[id].children as NodeId[]).map((child) => document.nodes[child].frames);

		expect(listInnerFrames(pasted.document, pasted.selected[0])).toEqual(
			listInnerFrames(columnarJointing, group)
		);
	});

	it('recognizes content that was removed after it was copied', () => {
		const text = findByType(granite, 'text');
		const { content } = copy(granite, [text]);
		const nodes = { ...granite.nodes, [text]: { type: 'redacted' } };

		expect(isRedactedSince(granite, content)).toBe(false);
		expect(isRedactedSince({ ...granite, nodes }, content)).toBe(true);
	});
});

describe('omitMedia', () => {
	const figure = { type: 'figure', media: MEDIA, alt: '' };

	it('drops unusable images with their connectors and keeps the rest', () => {
		const group = {
			type: 'group',
			children: ['figure', 'shape', 'line'],
			style: { background: { image: { media: MEDIA, fit: 'cover' } }, radius: 4 }
		};
		const line = { type: 'connector', from: { node: 'figure' }, to: { node: 'shape' }, stroke };
		const document = createDocument({ group });
		Object.assign(document.nodes, { figure, shape: rectangle, line });

		const usable = omitMedia(copy(document, ['group']).content, [MEDIA]);

		expect(usable?.nodes).toEqual({
			group: { type: 'group', children: ['shape'], style: { radius: 4 } },
			shape: rectangle
		});
	});

	it('leaves nothing when only unusable images were copied', () => {
		const { content } = copy(createDocument({ figure }), ['figure']);
		expect(omitMedia(content, [MEDIA])).toBeUndefined();
	});
});
