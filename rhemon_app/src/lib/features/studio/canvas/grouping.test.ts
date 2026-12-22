// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { BREAKPOINTS, mapLayoutContainers, readLayouts } from '#lib/features/documents/layout.ts';
import { applyTransaction, type Operation } from '#lib/features/documents/operations.ts';
import { buildDocumentTree } from '#lib/features/documents/tree.ts';
import type {
	ArticleDocument,
	Frame,
	Frames,
	GroupNode,
	NodeId
} from '#lib/features/documents/types.ts';
import {
	describeGroupBlocker,
	describeLayoutModeBlocker,
	describeUngroupBlocker,
	frameOperations,
	groupNodes,
	groupNodesWithAutoLayout,
	readGroupLayout,
	setGroupLayoutMode,
	ungroupNodes,
	updateAutoLayout
} from './grouping.ts';

const PLACEABLE = new Set(['group', 'heading', 'text', 'figure', 'facts', 'shape']);
const NO_PLACEMENT = { size: undefined, childBoxes: new Map() };

function createDocument(): ArticleDocument {
	return {
		schema: 1,
		root: 'article',
		nodes: {
			article: {
				type: 'article',
				children: ['title', 'intro', 'backdrop', 'badge'],
				layouts: {
					wide: { mode: 'free', width: 1200, height: 800 },
					medium: { mode: 'free', width: 720, height: 900 }
				}
			},
			title: {
				type: 'heading',
				content: [{ type: 'text', text: 'Title' }],
				frames: {
					wide: { x: 40, y: 40, width: 600, height: 80, z: 3 },
					medium: { x: 20, y: 20, width: 600, height: 80, z: 3 }
				}
			},
			intro: {
				type: 'text',
				blocks: [],
				frames: {
					wide: { x: 100, y: 200, width: 300, height: 120, z: 1 },
					medium: { x: 20, y: 200, width: 300, height: 120, z: 0 }
				},
				note: 'kept'
			},
			backdrop: {
				type: 'shape',
				shape: 'rectangle',
				fill: '#336699',
				frames: {
					wide: { x: 450, y: 220, width: 200, height: 100, z: 0, rotation: 90 },
					medium: { x: 360, y: 200, width: 200, height: 100, z: 1 }
				}
			},
			badge: {
				type: 'shape',
				shape: 'ellipse',
				fill: '#ff0000',
				frames: {
					wide: { x: 900, y: 600, width: 50, height: 50, z: 2 },
					medium: { x: 500, y: 600, width: 50, height: 50, z: 2 }
				}
			}
		},
		sources: {}
	};
}

function apply(document: ArticleDocument, operations: readonly Operation[]) {
	return applyTransaction(document, { label: 'Test', operations });
}

function listFrameViolations(document: ArticleDocument): string[] {
	const tree = buildDocumentTree(document);
	const containers = mapLayoutContainers(document, tree);
	const violations: string[] = [];
	for (const id of tree.order) {
		const node = document.nodes[id];
		if (!PLACEABLE.has(node.type)) continue;
		const container = document.nodes[containers.get(id)!];
		const layouts = readLayouts(container) ?? {};
		const frames = (node.frames ?? {}) as Frames;
		for (const breakpoint of BREAKPOINTS) {
			const free = layouts[breakpoint]?.mode === 'free';
			if (free && !frames[breakpoint]) violations.push(`missing ${breakpoint} ${id}`);
			if (!free && frames[breakpoint]) violations.push(`extra ${breakpoint} ${id}`);
		}
	}
	return violations;
}

describe('groupNodes', () => {
	it('wraps siblings in a free group placed at their bounds', () => {
		const document = createDocument();
		const { document: grouped } = apply(
			document,
			groupNodes(document, ['backdrop', 'intro'], 'group')
		);
		const group = grouped.nodes.group as GroupNode;

		expect(grouped.nodes.article.children).toEqual(['title', 'group', 'badge']);
		expect(group.children).toEqual(['intro', 'backdrop']);
		expect(group.frames?.wide).toEqual({ x: 100, y: 170, width: 500, height: 200, z: 1 });
		expect(group.layouts?.wide).toEqual({ mode: 'free', width: 500, height: 200 });
		expect(group.layouts?.medium).toEqual({ mode: 'free', width: 540, height: 120 });
		expect(grouped.nodes.intro.frames).toEqual({
			wide: { x: 0, y: 30, width: 300, height: 120, z: 1 },
			medium: { x: 0, y: 0, width: 300, height: 120, z: 0 }
		});
		expect(grouped.nodes.backdrop.frames).toEqual({
			wide: { x: 350, y: 50, width: 200, height: 100, z: 0, rotation: 90 },
			medium: { x: 340, y: 0, width: 200, height: 100, z: 1 }
		});
		expect(grouped.nodes.intro.note).toBe('kept');
		expect(listFrameViolations(grouped)).toEqual([]);
	});

	it('is undone exactly by the inverse transaction', () => {
		const document = createDocument();
		const { document: grouped, inverse } = apply(
			document,
			groupNodes(document, ['intro', 'badge'], 'group')
		);

		expect(applyTransaction(grouped, inverse).document).toEqual(document);
	});

	it('refuses headings and elements with different parents', () => {
		const document = createDocument();
		const { document: grouped } = apply(document, groupNodes(document, ['intro'], 'group'));

		expect(describeGroupBlocker(document, [])).toBeDefined();
		expect(describeGroupBlocker(document, ['title', 'intro'])).toMatch(/Headings/);
		expect(describeGroupBlocker(grouped, ['intro', 'badge'])).toMatch(/same parent/);
		expect(describeGroupBlocker(document, ['intro', 'badge'])).toBeUndefined();
	});

	it('creates an auto layout group without child frames', () => {
		const document = createDocument();
		const { document: grouped } = apply(
			document,
			groupNodesWithAutoLayout(document, ['intro', 'badge'], 'group', 'row')
		);
		const group = grouped.nodes.group as GroupNode;

		expect(group.layouts?.wide).toEqual({
			mode: 'auto',
			direction: 'row',
			gap: 16,
			padding: 0,
			align: 'start'
		});
		expect(grouped.nodes.intro.frames).toBeUndefined();
		expect(listFrameViolations(grouped)).toEqual([]);
	});
});

describe('ungroupNodes', () => {
	it('restores the original placement after grouping', () => {
		const document = createDocument();
		const { document: grouped } = apply(
			document,
			groupNodes(document, ['intro', 'backdrop'], 'group')
		);
		const { document: released } = apply(
			grouped,
			ungroupNodes(grouped, ['group'], () => 'backdrop-copy')
		);

		expect(released.nodes.article.children).toEqual(document.nodes.article.children);
		expect(released.nodes.group).toBeUndefined();
		for (const id of ['intro', 'backdrop', 'badge', 'title']) {
			expect(released.nodes[id].frames).toEqual(document.nodes[id].frames);
		}
		expect(listFrameViolations(released)).toEqual([]);
	});

	it('scales and rotates children with their group', () => {
		const document = createDocument();
		const { document: grouped } = apply(document, groupNodes(document, ['badge'], 'group'));
		const group = grouped.nodes.group as GroupNode;
		const scaled = {
			...grouped,
			nodes: {
				...grouped.nodes,
				group: {
					...group,
					frames: {
						...group.frames,
						wide: { x: 900, y: 600, width: 100, height: 100, z: 2, rotation: 90 }
					}
				}
			}
		};
		const { document: released } = apply(
			scaled,
			ungroupNodes(scaled, ['group'], () => 'backdrop-copy')
		);

		expect((released.nodes.badge.frames as Frames).wide).toEqual({
			x: 900,
			y: 600,
			width: 100,
			height: 100,
			z: 2,
			rotation: 90
		});
	});

	it('places children of an auto layout group in the group frame', () => {
		const document = createDocument();
		const { document: grouped } = apply(
			document,
			groupNodesWithAutoLayout(document, ['intro', 'badge'], 'group', 'column')
		);
		const { document: released } = apply(
			grouped,
			ungroupNodes(grouped, ['group'], () => 'backdrop-copy')
		);

		expect(listFrameViolations(released)).toEqual([]);
		expect((released.nodes.intro.frames as Frames).wide).toMatchObject({ x: 100, y: 200 });
	});

	it('dissolves styled groups', () => {
		const document = createDocument();
		const { document: grouped } = apply(document, groupNodes(document, ['intro'], 'group'));
		const style = { background: { color: '#ffffff' }, radius: 8 };
		const styled = {
			...grouped,
			nodes: { ...grouped.nodes, group: { ...grouped.nodes.group, style } }
		};

		expect(describeUngroupBlocker(styled, ['group'])).toBeUndefined();
	});

	it('refuses to drop the design of a group in a flowing layout', () => {
		const flowing: ArticleDocument = {
			schema: 1,
			root: 'article',
			nodes: {
				article: { type: 'article', children: ['title', 'group'] },
				title: { type: 'heading', content: [{ type: 'text', text: 'Title' }] },
				group: { type: 'group', children: ['intro'] },
				intro: { type: 'text', blocks: [] }
			},
			sources: {}
		};
		const styled = {
			...flowing,
			nodes: { ...flowing.nodes, group: { ...flowing.nodes.group, style: { radius: 8 } } }
		};

		expect(describeUngroupBlocker(flowing, ['group'])).toBeUndefined();
		expect(describeUngroupBlocker(styled, ['group'])).toMatch(/lose the group's design/);
	});

	it('keeps the design of a group as a shape behind its elements', () => {
		const document = createDocument();
		const { document: grouped } = apply(document, groupNodes(document, ['intro'], 'group'));
		const shadows = [{ x: 0, y: 4, blur: 8, spread: 0, color: '#00000040' }];
		const style = {
			background: { color: '#ffeedd', gradient: { type: 'linear', angle: 90, stops: [] } },
			border: { width: 2, color: '#112233' },
			radius: 8,
			shadows
		};
		const group = { ...grouped.nodes.group, style } as GroupNode;
		const styled = { ...grouped, nodes: { ...grouped.nodes, group } };
		const { document: released } = apply(
			styled,
			ungroupNodes(styled, ['group'], () => 'kept')
		);

		const kept = released.nodes.kept;
		const groupFrame = (group.frames as Frames).wide;
		const introFrame = (released.nodes.intro.frames as Frames).wide as Frame;
		expect(kept).toMatchObject({
			type: 'shape',
			shape: 'rectangle',
			fill: '#ffeedd',
			style: {
				background: { gradient: style.background.gradient },
				border: style.border,
				radius: 8,
				shadows
			}
		});
		expect((kept.frames as Frames).wide).toMatchObject({ ...groupFrame, z: introFrame.z - 1 });
		const order = released.nodes.article.children as NodeId[];
		expect(order.indexOf('kept')).toBeLessThan(order.indexOf('intro'));
		expect(listFrameViolations(released)).toEqual([]);
	});

	it('adds no shape for a group without design', () => {
		const document = createDocument();
		const { document: grouped } = apply(document, groupNodes(document, ['intro'], 'group'));
		const { document: released } = apply(
			grouped,
			ungroupNodes(grouped, ['group'], () => 'kept')
		);

		expect(released.nodes.kept).toBeUndefined();
	});

	it('dissolves named and locked groups', () => {
		const document = createDocument();
		const { document: grouped } = apply(document, groupNodes(document, ['intro'], 'group'));
		const named = {
			...grouped,
			nodes: {
				...grouped.nodes,
				group: { ...grouped.nodes.group, name: 'Card', locked: true }
			}
		};

		expect(describeUngroupBlocker(named, ['group'])).toBeUndefined();
		const { document: released } = apply(
			named,
			ungroupNodes(named, ['group'], () => 'kept')
		);
		expect(released.nodes.group).toBeUndefined();
		expect(listFrameViolations(released)).toEqual([]);
	});

	it('drops the style link of the group and keeps those of its elements', () => {
		const document = createDocument();
		const linked = {
			...document,
			nodes: { ...document.nodes, intro: { ...document.nodes.intro, stylePreset: 'quote' } }
		};
		const { document: grouped } = apply(linked, groupNodes(linked, ['intro'], 'group'));
		const style = { radius: 8 };
		const group = { ...grouped.nodes.group, style, stylePreset: 'card' };
		const styled = { ...grouped, nodes: { ...grouped.nodes, group } };

		expect(describeUngroupBlocker(styled, ['group'])).toBeUndefined();
		const { document: released } = apply(
			styled,
			ungroupNodes(styled, ['group'], () => 'kept')
		);
		expect(released.nodes.kept).toMatchObject({ type: 'shape', style });
		expect(released.nodes.kept).not.toHaveProperty('stylePreset');
		expect(released.nodes.intro.stylePreset).toBe('quote');
	});

	it('refuses groups with fields Studio does not know', () => {
		const document = createDocument();
		const { document: grouped } = apply(document, groupNodes(document, ['intro'], 'group'));
		const extended = {
			...grouped,
			nodes: { ...grouped.nodes, group: { ...grouped.nodes.group, style: { tone: 'dark' } } }
		};

		expect(describeUngroupBlocker(grouped, ['group'])).toBeUndefined();
		expect(describeUngroupBlocker(extended, ['group'])).toMatch(/cannot preserve/);
		expect(describeUngroupBlocker(grouped, ['intro'])).toBeDefined();
	});
});

describe('group layouts', () => {
	function createGroupedDocument() {
		const document = createDocument();
		return apply(document, groupNodes(document, ['intro', 'badge'], 'group')).document;
	}

	it('switches between free, auto and flow layouts per breakpoint', () => {
		const grouped = createGroupedDocument();
		const toRow = apply(grouped, setGroupLayoutMode(grouped, 'group', 'wide', 'row', NO_PLACEMENT));
		const row = toRow.document;

		expect(readGroupLayout(row.nodes.group as GroupNode, 'wide').mode).toBe('row');
		expect(readGroupLayout(row.nodes.group as GroupNode, 'medium').mode).toBe('free');
		expect((row.nodes.intro.frames as Frames).wide).toBeUndefined();
		expect(listFrameViolations(row)).toEqual([]);

		const childBoxes = new Map([
			['intro', { x: 0, y: 0, width: 300, height: 120 }],
			['badge', { x: 316, y: 0, width: 50, height: 50 }]
		]);
		const free = apply(
			row,
			setGroupLayoutMode(row, 'group', 'wide', 'free', {
				size: { width: 366, height: 120 },
				childBoxes
			})
		).document;

		expect((free.nodes.group as GroupNode).layouts?.wide).toEqual({
			mode: 'free',
			width: 366,
			height: 120
		});
		expect((free.nodes.badge.frames as Frames).wide).toEqual({
			x: 316,
			y: 0,
			width: 50,
			height: 50,
			z: 1
		});
		expect(listFrameViolations(free)).toEqual([]);

		const flow = apply(
			free,
			setGroupLayoutMode(free, 'group', 'medium', 'flow', NO_PLACEMENT)
		).document;
		expect(readGroupLayout(flow.nodes.group as GroupNode, 'medium')).toMatchObject({
			mode: 'free',
			inheritedFrom: 'wide'
		});
		expect(listFrameViolations(flow)).toEqual([]);
		expect(applyTransaction(row, toRow.inverse).document).toEqual(grouped);
	});

	it('keeps medium from leaving an inherited wide layout for flow', () => {
		const grouped = createGroupedDocument();
		const group = grouped.nodes.group as GroupNode;

		expect(describeLayoutModeBlocker(group, 'medium', 'flow')).toBeDefined();
		expect(describeLayoutModeBlocker(group, 'wide', 'flow')).toBeUndefined();
	});

	it('changes auto layout settings and keeps unknown fields', () => {
		const document = createDocument();
		const grouped = apply(
			document,
			groupNodesWithAutoLayout(document, ['intro'], 'group', 'row')
		).document;
		const group = grouped.nodes.group as GroupNode;
		const extended = {
			...grouped,
			nodes: {
				...grouped.nodes,
				group: {
					...group,
					layouts: { ...group.layouts, wide: { ...group.layouts?.wide, wrap: true } }
				}
			}
		} as ArticleDocument;
		const changed = apply(
			extended,
			updateAutoLayout(extended, 'group', 'wide', { gap: 24, align: 'center' })
		).document;

		expect((changed.nodes.group as GroupNode).layouts?.wide).toEqual({
			mode: 'auto',
			direction: 'row',
			gap: 24,
			padding: 0,
			align: 'center',
			wrap: true
		});
		expect(readGroupLayout(changed.nodes.group as GroupNode, 'wide').auto).toEqual({
			gap: 24,
			padding: 0,
			align: 'center'
		});
	});

	it('resizes the canvas of an unscaled free group with its frame', () => {
		const grouped = createGroupedDocument();
		const group = grouped.nodes.group as GroupNode;
		const frame = { ...group.frames!.wide!, width: 900, height: 400 };
		const resized = apply(grouped, frameOperations(grouped, 'group', 'wide', frame)).document;

		expect((resized.nodes.group as GroupNode).layouts?.wide).toEqual({
			mode: 'free',
			width: 900,
			height: 400
		});
		expect((resized.nodes.group as GroupNode).layouts?.medium).toEqual(group.layouts?.medium);
	});

	it('leaves the canvas of a scaled group alone when it is resized', () => {
		const grouped = createGroupedDocument();
		const group = grouped.nodes.group as GroupNode;
		const scaled = {
			...grouped,
			nodes: {
				...grouped.nodes,
				group: {
					...group,
					frames: { ...group.frames, wide: { ...group.frames!.wide!, width: 425 } }
				}
			}
		} as ArticleDocument;
		const frame = { ...group.frames!.wide!, width: 600 };

		expect(frameOperations(scaled, 'group', 'wide', frame)).toHaveLength(1);
	});
});
