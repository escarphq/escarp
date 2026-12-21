// SPDX-License-Identifier: AGPL-3.0-only

import columnarJointing from '#lib/fixtures/documents/columnar-jointing.json';
import fieldNotes from '#lib/fixtures/documents/field-notes-profile.json';
import granite from '#lib/fixtures/documents/granite.json';
import lakeBaikal from '#lib/fixtures/documents/lake-baikal.json';
import leafShapes from '#lib/fixtures/documents/leaf-shapes.json';
import platonicSolids from '#lib/fixtures/documents/platonic-solids.json';
import redactionMarkers from '#lib/fixtures/documents/redaction-markers.json';
import tiltedStrata from '#lib/fixtures/documents/tilted-strata.json';
import { resolveConnector } from '#lib/features/documents/connectors.ts';
import { listInlineContents } from '#lib/features/documents/element-contents.ts';
import { BREAKPOINTS, mapLayoutContainers, resolveLayout } from '#lib/features/documents/layout.ts';
import { buildDocumentTree, isPlaceable } from '#lib/features/documents/tree.ts';
import type { ArticleDocument, NodeId } from '#lib/features/documents/types.ts';
import { isCopyableNode } from '../canvas/copyable-node.ts';
import { isRecord } from '../canvas/value-rules.ts';
import type { MeasuredCanvas } from './copy-elements.ts';

type FixtureName =
	| 'columnarJointing'
	| 'fieldNotes'
	| 'granite'
	| 'lakeBaikal'
	| 'leafShapes'
	| 'platonicSolids'
	| 'redactionMarkers'
	| 'tiltedStrata';

export const FIXTURES = {
	columnarJointing,
	fieldNotes,
	granite,
	lakeBaikal,
	leafShapes,
	platonicSolids,
	redactionMarkers,
	tiltedStrata
} as unknown as Readonly<Record<FixtureName, ArticleDocument>>;

const MEASURED_WIDTH = 600;
const MEASURED_HEIGHT = 80;

export function createIds(): () => string {
	let next = 0;
	return () => {
		next += 1;
		return `019b0000-0000-7000-8000-${next.toString(16).padStart(12, '0')}`;
	};
}

export function measureCanvas(document: ArticleDocument): MeasuredCanvas {
	const boxes = buildDocumentTree(document).order.map((id, index) => {
		const y = index * MEASURED_HEIGHT;
		const box = { x: 0, y, width: MEASURED_WIDTH, height: MEASURED_HEIGHT, rotation: 0 };
		return [id, box] as const;
	});
	return { breakpoint: 'wide', width: 1280, boxes: new Map(boxes) };
}

export function findByType(document: ArticleDocument, type: string): NodeId {
	return buildDocumentTree(document).order.find((id) => document.nodes[id].type === type)!;
}

export function listArticleMembers(document: ArticleDocument): NodeId[] {
	const tree = buildDocumentTree(document);
	const containers = mapLayoutContainers(document, tree);
	const isCopyable = (id: NodeId): boolean =>
		isCopyableNode(document.nodes[id]) && (tree.children.get(id) ?? []).every(isCopyable);
	return tree.order.filter((id) => containers.get(id) === document.root && isCopyable(id));
}

function listCitations(document: ArticleDocument): Record<string, unknown>[] {
	return Object.values(document.nodes)
		.flatMap(listInlineContents)
		.flatMap((content) => (Array.isArray(content) ? (content as unknown[]) : []))
		.filter(isRecord)
		.filter(({ type }) => type === 'citation');
}

function listAssignedIds(value: unknown): string[] {
	if (Array.isArray(value)) return value.flatMap(listAssignedIds);
	if (!isRecord(value)) return [];
	const own = typeof value.id === 'string' ? [value.id] : [];
	return [...own, ...Object.values(value).flatMap(listAssignedIds)];
}

function hasRepeatedIds(document: ArticleDocument): boolean {
	const ids = [
		...Object.keys(document.nodes),
		...Object.keys(document.sources),
		...Object.values(document.nodes).flatMap(listAssignedIds)
	];
	return new Set(ids).size !== ids.length;
}

export function findProblems(document: ArticleDocument): string[] {
	const tree = buildDocumentTree(document);
	const containers = mapLayoutContainers(document, tree);
	const problems: string[] = [];
	if (tree.order.length !== Object.keys(document.nodes).length) problems.push('unreachable nodes');
	if (hasRepeatedIds(document)) problems.push('repeated ids');
	for (const { sources } of listCitations(document)) {
		const known = (sources as string[]).every((id) => Object.hasOwn(document.sources, id));
		if (!known) problems.push('unknown source');
	}
	for (const [id, node] of Object.entries(document.nodes)) {
		const connector = resolveConnector(node);
		const ends = connector ? [connector.from.node, connector.to.node] : [];
		if (!ends.every((end) => Object.hasOwn(document.nodes, end))) problems.push('loose connector');
		if (!isPlaceable(node)) continue;
		const container = document.nodes[containers.get(id)!];
		for (const breakpoint of BREAKPOINTS) {
			const free = resolveLayout(container, breakpoint)?.source === breakpoint;
			const placed = node.frames?.[breakpoint] !== undefined;
			if (free !== placed) problems.push(`frame of ${node.type} for ${breakpoint}`);
		}
	}
	return problems;
}
