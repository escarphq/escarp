// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';
import { resolveConnectorLayer } from '#lib/features/documents/connectors.ts';
import {
	BREAKPOINTS,
	canonicalizeFrame,
	mapLayoutContainers,
	resolveLayout
} from '#lib/features/documents/layout.ts';
import { setFrame, type Operation } from '#lib/features/documents/operations.ts';
import { countPathPoints, MAX_DOCUMENT_PATH_POINTS } from '#lib/features/documents/paths.ts';
import { buildDocumentTree, type DocumentTree } from '#lib/features/documents/tree.ts';
import type {
	ArticleDocument,
	Breakpoint,
	DocumentNode,
	Frame,
	Frames,
	NodeId
} from '#lib/features/documents/types.ts';
import { isConnector } from '../connectors/connections.ts';
import { PLACEMENT_GAP } from './document-end.ts';
import { countCopiedPoints, isCopyableSubtree, prepareSubtreeCopies } from './duplicate.ts';
import { boundingRect } from './geometry.ts';
import { findTopZ } from './transforms.ts';

interface Extent {
	top: number;
	bottom: number;
}

function listDescendants(tree: DocumentTree, id: NodeId): NodeId[] {
	const descendants: NodeId[] = [];
	const visit = (parent: NodeId) => {
		for (const child of tree.children.get(parent) ?? []) {
			descendants.push(child);
			visit(child);
		}
	};
	visit(id);
	return descendants;
}

function readFrame(node: DocumentNode | undefined, breakpoint: Breakpoint): Frame | undefined {
	return (node?.frames as Frames | undefined)?.[breakpoint];
}

function measureExtent(frames: readonly Frame[]): Extent | undefined {
	if (frames.length === 0) return undefined;
	const rects = frames.map((frame) => boundingRect({ ...frame, rotation: frame.rotation ?? 0 }));
	return {
		top: Math.min(...rects.map(({ y }) => y)),
		bottom: Math.max(...rects.map(({ y, height }) => y + height))
	};
}

export function findEnclosingSection(
	document: ArticleDocument,
	tree: DocumentTree,
	ids: readonly NodeId[]
): NodeId | undefined {
	const parents = new Map<NodeId, NodeId>();
	for (const [parent, children] of tree.children) {
		for (const child of children) parents.set(child, parent);
	}
	const sectionsOf = (id: NodeId) => {
		const sections: NodeId[] = [];
		for (
			let current: NodeId | undefined = id;
			current !== undefined;
			current = parents.get(current)
		) {
			if (document.nodes[current]?.type === 'section') sections.push(current);
		}
		return sections;
	};
	const [first, ...rest] = ids.map(sectionsOf);
	return first?.find((section) => rest.every((sections) => sections.includes(section)));
}

export function describeSectionDuplicateBlocker(
	document: ArticleDocument,
	id: NodeId | undefined
): string | undefined {
	if (id === undefined || document.nodes[id]?.type !== 'section') {
		return m.studio_blocker_select_in_section();
	}
	const tree = buildDocumentTree(document);
	if (!isCopyableSubtree(document, tree, id)) return m.studio_blocker_section_unsupported();
	const added = countCopiedPoints(document, tree, id);
	return added > 0 && countPathPoints(document) + added > MAX_DOCUMENT_PATH_POINTS
		? m.studio_blocker_point_limit()
		: undefined;
}

export interface SectionDuplicate {
	operations: Operation[];
	copies: ReadonlyMap<NodeId, NodeId>;
}

const NOTHING: SectionDuplicate = { operations: [], copies: new Map() };

export function duplicateSection(
	document: ArticleDocument,
	sectionId: NodeId,
	createId: () => NodeId
): SectionDuplicate {
	const tree = buildDocumentTree(document);
	const parent = [...tree.children].find(([, children]) => children.includes(sectionId));
	if (!parent || document.nodes[sectionId]?.type !== 'section') return NOTHING;
	const [parentId, siblings] = parent;
	const containers = mapLayoutContainers(document, tree);
	const containerId = containers.get(sectionId) ?? document.root;
	const container = document.nodes[containerId];
	const copies = prepareSubtreeCopies(document, tree, [sectionId], createId);
	const copied = copies.copy(sectionId);
	if (!copied) return NOTHING;
	const { nodeId, nodes } = copied;
	const inside = new Set([sectionId, ...listDescendants(tree, sectionId)]);
	const placed = [...inside].filter((id) => containers.get(id) === containerId);
	const members = Object.keys(document.nodes).filter(
		(id) => !inside.has(id) && containers.get(id) === containerId
	);
	const shifted: Operation[] = [];
	const topLayers = BREAKPOINTS.map((breakpoint) => findTopZ(document, breakpoint));
	for (const breakpoint of BREAKPOINTS) {
		if (resolveLayout(container, breakpoint)?.source !== breakpoint) continue;
		const own = placed.flatMap((id) => {
			const frame = readFrame(document.nodes[id], breakpoint);
			return frame ? [{ id, frame }] : [];
		});
		const extent = measureExtent(own.map(({ frame }) => frame));
		if (!extent) continue;
		const shift = extent.bottom - extent.top + PLACEMENT_GAP;
		const top = findTopZ(document, breakpoint);
		own
			.toSorted((a, b) => a.frame.z - b.frame.z)
			.forEach(({ id, frame }, rank) => {
				const copyId = copies.copyIds.get(id) as NodeId;
				const copy = nodes[copyId];
				copy.frames = {
					...(copy.frames as Frames),
					[breakpoint]: canonicalizeFrame({ ...frame, y: frame.y + shift, z: top + 1 + rank })
				};
			});
		for (const id of members) {
			const frame = readFrame(document.nodes[id], breakpoint);
			if (!frame || frame.y < extent.bottom) continue;
			shifted.push(setFrame(id, breakpoint, canonicalizeFrame({ ...frame, y: frame.y + shift })));
		}
	}
	const connectorBase = Math.max(...topLayers) + 1 + placed.length;
	placed
		.filter((id) => isConnector(document.nodes[id]))
		.toSorted(
			(a, b) => resolveConnectorLayer(document.nodes[a]) - resolveConnectorLayer(document.nodes[b])
		)
		.forEach((id, rank) => {
			const copyId = copies.copyIds.get(id);
			if (copyId !== undefined && nodes[copyId]) nodes[copyId].z = connectorBase + rank;
		});
	const index = siblings.indexOf(sectionId) + 1;
	return {
		operations: [{ type: 'insertNode', parentId, index, nodeId, nodes }, ...shifted],
		copies: copies.copyIds
	};
}
