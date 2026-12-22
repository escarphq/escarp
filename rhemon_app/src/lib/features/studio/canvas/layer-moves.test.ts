// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { applyTransaction } from '#lib/features/documents/operations.ts';
import { buildDocumentTree } from '#lib/features/documents/tree.ts';
import type { ArticleDocument, Frames, NodeId } from '#lib/features/documents/types.ts';
import { FrameRelocation } from './container-frames.ts';
import {
	planIndent,
	planOutdent,
	planReadingMove,
	planSiblingMove,
	type LayerMovePlan
} from './layer-moves.ts';

function createDocument(): ArticleDocument {
	return {
		schema: 1,
		root: 'article',
		nodes: {
			article: {
				type: 'article',
				children: ['title', 'card', 'note', 'history'],
				layouts: {
					wide: { mode: 'free', width: 1200, height: 900 },
					compact: { mode: 'free', width: 400, height: 1600 }
				}
			},
			title: {
				type: 'heading',
				content: [{ type: 'text', text: 'Granite' }],
				frames: {
					wide: { x: 40, y: 40, width: 600, height: 80, z: 0 },
					compact: { x: 20, y: 20, width: 360, height: 80, z: 0 }
				}
			},
			card: {
				type: 'group',
				children: ['badge', 'caption'],
				layouts: { wide: { mode: 'free', width: 200, height: 100 } },
				frames: {
					wide: { x: 500, y: 300, width: 400, height: 200, z: 4 },
					compact: { x: 20, y: 400, width: 360, height: 180, z: 1 }
				}
			},
			badge: {
				type: 'shape',
				shape: 'rectangle',
				fill: '#112233',
				frames: { wide: { x: 10, y: 20, width: 50, height: 30, z: 0 } }
			},
			caption: {
				type: 'text',
				blocks: [],
				frames: { wide: { x: 100, y: 60, width: 80, height: 20, z: 1 } }
			},
			note: {
				type: 'text',
				blocks: [],
				frames: {
					wide: { x: 100, y: 600, width: 300, height: 60, z: 2 },
					compact: { x: 20, y: 700, width: 360, height: 60, z: 2 }
				}
			},
			history: { type: 'section', children: ['history-heading', 'quote'] },
			'history-heading': {
				type: 'heading',
				content: [{ type: 'text', text: 'History' }],
				frames: {
					wide: { x: 40, y: 700, width: 600, height: 60, z: 3 },
					compact: { x: 20, y: 800, width: 360, height: 60, z: 3 }
				}
			},
			quote: {
				type: 'text',
				blocks: [],
				frames: {
					wide: { x: 40, y: 780, width: 600, height: 60, z: 5 },
					compact: { x: 20, y: 880, width: 360, height: 60, z: 4 }
				}
			}
		},
		sources: {}
	};
}

function readBlocker(plan: LayerMovePlan): string | undefined {
	return 'blocker' in plan ? plan.blocker : undefined;
}

function apply(document: ArticleDocument, plan: LayerMovePlan): ArticleDocument {
	if ('blocker' in plan) throw new Error(plan.blocker);
	return applyTransaction(document, { label: 'Move', operations: plan.operations }).document;
}

function childrenOf(document: ArticleDocument, id: NodeId): unknown {
	return document.nodes[id].children;
}

function framesOf(document: ArticleDocument, id: NodeId): Frames | undefined {
	return document.nodes[id].frames as Frames | undefined;
}

function documentFrame(document: ArticleDocument, id: NodeId) {
	return new FrameRelocation(document, buildDocumentTree(document)).toDocumentFrame(id, 'wide');
}

describe('planReadingMove', () => {
	it.each([
		['a heading', ['history-heading'], { parentId: 'article', index: 2 }, 'top of their section'],
		['into itself', ['card'], { parentId: 'card', index: 0 }, 'into itself'],
		['a section into a group', ['history'], { parentId: 'card', index: 0 }, 'only be placed'],
		[
			'before a leading heading',
			['note'],
			{ parentId: 'history', index: 0 },
			'heading stays first'
		],
		['into a text element', ['note'], { parentId: 'quote', index: 0 }, 'only be placed in']
	])('refuses %s', (_case, ids, target, blocker) => {
		const plan = planReadingMove(createDocument(), ids, target);
		expect(readBlocker(plan)).toContain(blocker);
	});

	it('refuses locked elements and locked destinations', () => {
		const document = createDocument();
		document.nodes.card = { ...document.nodes.card, locked: true };

		expect(
			readBlocker(planReadingMove(document, ['badge'], { parentId: 'article', index: 1 }))
		).toContain('Locked');
		expect(
			readBlocker(planReadingMove(document, ['note'], { parentId: 'card', index: 0 }))
		).toContain('destination is locked');
	});

	it('refuses sections that would be nested too deeply', () => {
		const document = createDocument();
		const nodes = document.nodes;
		let parent = 'history';
		for (const depth of [2, 3, 4, 5]) {
			const id = `level-${depth}`;
			nodes[id] = { type: 'section', children: [`${id}-heading`] };
			nodes[`${id}-heading`] = { type: 'heading', content: [] };
			nodes[parent] = {
				...nodes[parent],
				children: [...(childrenOf(document, parent) as NodeId[]), id]
			};
			parent = id;
		}
		nodes.extra = { type: 'section', children: ['extra-heading'] };
		nodes['extra-heading'] = { type: 'heading', content: [] };
		nodes.article = {
			...nodes.article,
			children: ['title', 'card', 'note', 'history', 'extra']
		};

		expect(
			readBlocker(planReadingMove(document, ['extra'], { parentId: 'level-5', index: 1 }))
		).toContain('5 levels');
	});

	it('moves several elements in reading order before the anchor', () => {
		const document = createDocument();
		const moved = apply(
			document,
			planReadingMove(document, ['quote', 'note'], { parentId: 'history', index: 1 })
		);

		expect(childrenOf(moved, 'article')).toEqual(['title', 'card', 'history']);
		expect(childrenOf(moved, 'history')).toEqual(['history-heading', 'note', 'quote']);
		expect(framesOf(moved, 'note')).toEqual(framesOf(document, 'note'));
	});

	it('keeps the visual position when an element leaves a scaled group', () => {
		const document = createDocument();
		const before = documentFrame(document, 'caption');
		const moved = apply(
			document,
			planReadingMove(document, ['caption'], { parentId: 'article', index: 4 })
		);

		expect(childrenOf(moved, 'article')).toEqual(['title', 'card', 'note', 'history', 'caption']);
		expect(framesOf(moved, 'caption')?.wide).toEqual({
			x: Math.round(before!.x),
			y: Math.round(before!.y),
			width: Math.round(before!.width),
			height: Math.round(before!.height),
			z: 6
		});
		expect(framesOf(moved, 'caption')?.compact).toMatchObject({
			x: 20,
			width: 160,
			height: 40,
			z: 5
		});
	});

	it('keeps the visual position when an element enters a group and drops frames it cannot use', () => {
		const document = createDocument();
		const before = documentFrame(document, 'note');
		const moved = apply(
			document,
			planReadingMove(document, ['note'], { parentId: 'card', index: 2 })
		);
		const after = documentFrame(moved, 'note');

		expect(childrenOf(moved, 'card')).toEqual(['badge', 'caption', 'note']);
		expect(framesOf(moved, 'note')).toEqual({
			wide: { x: -200, y: 150, width: 150, height: 30, z: 2 }
		});
		expect(after).toMatchObject({ x: before!.x, y: before!.y, width: before!.width });
	});

	it('keeps rotated groups in place', () => {
		const document = createDocument();
		const card = document.nodes.card;
		document.nodes.card = {
			...card,
			frames: {
				...(card.frames as Frames),
				wide: { x: 500, y: 300, width: 400, height: 200, z: 4, rotation: 90 }
			}
		};
		const before = documentFrame(document, 'badge');
		const moved = apply(
			document,
			planReadingMove(document, ['badge'], { parentId: 'article', index: 1 })
		);

		expect(framesOf(moved, 'badge')?.wide).toMatchObject({
			x: Math.round(before!.x),
			y: Math.round(before!.y),
			rotation: 90
		});
	});
});

describe('keyboard moves', () => {
	it('moves among siblings and stops at the edges', () => {
		const document = createDocument();

		expect(
			childrenOf(apply(document, planSiblingMove(document, ['note'], 'up')), 'article')
		).toEqual(['title', 'note', 'card', 'history']);
		expect(readBlocker(planSiblingMove(document, ['card'], 'up'))).toContain('top');
		expect(readBlocker(planSiblingMove(document, ['history'], 'down'))).toContain('bottom');
		expect(readBlocker(planSiblingMove(document, ['note', 'quote'], 'down'))).toContain(
			'same group or section'
		);
	});

	it('indents into the container above and outdents after the parent', () => {
		const document = createDocument();
		const indented = apply(document, planIndent(document, ['note']));
		const outdented = apply(indented, planOutdent(indented, ['note']));

		expect(childrenOf(indented, 'card')).toEqual(['badge', 'caption', 'note']);
		expect(childrenOf(outdented, 'article')).toEqual(['title', 'card', 'note', 'history']);
		expect(readBlocker(planIndent(document, ['card']))).toContain('no group or section');
		expect(readBlocker(planOutdent(document, ['card']))).toContain('top level');
	});
});
