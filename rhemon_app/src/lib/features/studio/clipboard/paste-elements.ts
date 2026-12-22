// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';
import { listInlineContents } from '#lib/features/documents/element-contents.ts';
import { listKnownInlines } from '#lib/features/documents/content.ts';
import { remintElementIds } from '#lib/features/documents/element-ids.ts';
import { isLayoutContainer, mapLayoutContainers } from '#lib/features/documents/layout.ts';
import type { InsertNodeOperation, Transaction } from '#lib/features/documents/operations.ts';
import { buildDocumentTree, type DocumentTree } from '#lib/features/documents/tree.ts';
import type {
	ArticleDocument,
	DocumentNode,
	NodeId,
	Typography
} from '#lib/features/documents/types.ts';
import { withStylePresetOf } from '../canvas/copyable-node.ts';
import { isConnector, remapConnector } from '../connectors/connections.ts';
import { findDefaultTypography } from '../style/default-typography.ts';
import { listChildren, type ClipboardContent } from './clipboard-content.ts';
import { placePasted } from './paste-placement.ts';
import { remapCitations, resolvePastedSources } from './paste-sources.ts';

export interface PasteTarget {
	container: NodeId;
	after: NodeId | undefined;
}

export interface PastedElements {
	transaction: Transaction;
	selected: readonly NodeId[];
	missingSources: number;
	convertedHeadings: number;
}

interface Spot {
	parentId: NodeId;
	index: number;
}

const PARENT_TYPES: ReadonlySet<string> = new Set(['article', 'profile', 'section', 'group']);

function readChildren(document: ArticleDocument, id: NodeId): readonly NodeId[] {
	const children: unknown = document.nodes[id].children;
	return Array.isArray(children) ? (children as NodeId[]) : [];
}

function findParent(tree: DocumentTree, id: NodeId): NodeId | undefined {
	return [...tree.children].find(([, children]) => children.includes(id))?.[0];
}

function findSpot(
	document: ArticleDocument,
	tree: DocumentTree,
	{ container, after }: PasteTarget
): Spot {
	const parentId = after === undefined ? undefined : findParent(tree, after);
	if (
		after === undefined ||
		parentId === undefined ||
		!PARENT_TYPES.has(document.nodes[parentId].type)
	) {
		return { parentId: container, index: readChildren(document, container).length };
	}
	return { parentId, index: readChildren(document, parentId).indexOf(after) + 1 };
}

function findSectionSpot(document: ArticleDocument, tree: DocumentTree, spot: Spot): Spot {
	const { parentId, index } = spot;
	const outer = document.nodes[parentId].type === 'section' && findParent(tree, parentId);
	if (outer) {
		return { parentId: outer, index: readChildren(document, outer).indexOf(parentId) + 1 };
	}
	const siblings = readChildren(document, parentId);
	const next = siblings.findIndex(
		(id, position) => position >= index && document.nodes[id]?.type === 'section'
	);
	return { parentId, index: next === -1 ? siblings.length : next };
}

function convertHeading(heading: DocumentNode, createId: () => string): DocumentNode {
	const { content, style } = heading;
	const own = (style as { typography?: Typography } | undefined)?.typography;
	return {
		type: 'text',
		blocks: [{ type: 'paragraph', id: createId(), content }],
		style: { ...(style ?? {}), typography: { ...findDefaultTypography(heading, 2), ...own } }
	};
}

export function isRedactedSince(document: ArticleDocument, content: ClipboardContent): boolean {
	return Object.keys(content.nodes).some((id) => {
		const node = Object.hasOwn(document.nodes, id) ? document.nodes[id] : undefined;
		if (!node) return false;
		return (
			node.type === 'redacted' ||
			listInlineContents(node)
				.flatMap(listKnownInlines)
				.some(({ type }) => type === 'redaction')
		);
	});
}

function groupIntoSections({ roots, nodes }: ClipboardContent): {
	loose: NodeId[];
	sections: NodeId[][];
} {
	const loose: NodeId[] = [];
	const sections: NodeId[][] = [];
	for (const id of roots) {
		if (nodes[id].type === 'heading') sections.push([id]);
		else (sections.at(-1) ?? loose).push(id);
	}
	return { loose, sections };
}

export function pasteElements(
	document: ArticleDocument,
	content: ClipboardContent,
	target: PasteTarget,
	createId: () => string
): PastedElements {
	const tree = buildDocumentTree(document);
	const spot = findSpot(document, tree, target);
	const parent = document.nodes[spot.parentId];
	const container = isLayoutContainer(parent)
		? spot.parentId
		: (mapLayoutContainers(document, tree).get(spot.parentId) ?? document.root);
	const inGroup = parent.type === 'group';
	const placement = placePasted(document, container, content);
	const sources = resolvePastedSources(document, content, createId);
	const copies = new Map(Object.keys(content.nodes).map((id) => [id, createId()]));
	const copyOf = (id: NodeId) => copies.get(id)!;

	function createNode(id: NodeId): DocumentNode {
		const pasted = withStylePresetOf(document, content.nodes[id]);
		const cited = remapCitations(pasted, sources.ids) as DocumentNode;
		const node = remintElementIds(cited, createId);
		if (isConnector(node)) {
			const { z, ...connector } = remapConnector(node, copies);
			const layer = placement.connectorLayers.get(id) ?? z;
			return layer ? { ...connector, z: layer } : connector;
		}
		if (node.type === 'group') return { ...node, children: listChildren(node).map(copyOf) };
		return inGroup && node.type === 'heading' ? convertHeading(node, createId) : node;
	}

	function collectSubtree(id: NodeId, nodes: Record<NodeId, DocumentNode>) {
		nodes[copyOf(id)] = createNode(id);
		for (const child of listChildren(content.nodes[id])) collectSubtree(child, nodes);
	}

	function createRoot(id: NodeId): Record<NodeId, DocumentNode> {
		const nodes: Record<NodeId, DocumentNode> = {};
		collectSubtree(id, nodes);
		const frames = placement.frames.get(id);
		if (frames) nodes[copyOf(id)] = { ...nodes[copyOf(id)], frames };
		return nodes;
	}

	const { loose, sections } = inGroup
		? { loose: [...content.roots], sections: [] }
		: groupIntoSections(content);
	const sectionSpot = findSectionSpot(document, tree, spot);
	const shift = sectionSpot.parentId === spot.parentId ? loose.length : 0;
	const inserted: InsertNodeOperation[] = [
		...loose.map((id, position) => ({
			type: 'insertNode' as const,
			parentId: spot.parentId,
			index: spot.index + position,
			nodeId: copyOf(id),
			nodes: createRoot(id)
		})),
		...sections.map((members, position) => {
			const nodeId = createId();
			const section = { type: 'section', children: members.map(copyOf) };
			return {
				type: 'insertNode' as const,
				parentId: sectionSpot.parentId,
				index: sectionSpot.index + shift + position,
				nodeId,
				nodes: Object.assign({ [nodeId]: section }, ...members.map(createRoot)) as Record<
					NodeId,
					DocumentNode
				>
			};
		})
	];
	return {
		transaction: {
			label: m.studio_menu_paste(),
			operations: [...sources.operations, ...inserted]
		},
		selected: content.roots.map(copyOf),
		missingSources: sources.missing,
		convertedHeadings: inGroup
			? content.roots.filter((id) => content.nodes[id].type === 'heading').length
			: 0
	};
}
