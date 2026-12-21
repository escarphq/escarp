// SPDX-License-Identifier: AGPL-3.0-only

import { resolveConnector } from '#lib/features/documents/connectors.ts';
import { BREAKPOINTS, resolveLayout } from '#lib/features/documents/layout.ts';
import {
	MAX_CSL_ITEM_BYTES,
	MAX_FRAME_SIZE,
	MAX_NODES,
	MAX_SOURCES,
	MAX_TREE_DEPTH
} from '#lib/features/documents/limits.ts';
import { isPlaceable } from '#lib/features/documents/tree.ts';
import type { DocumentNode, Frames, NodeId } from '#lib/features/documents/types.ts';
import { isCopyableFrame, isCopyableNode } from '../canvas/copyable-node.ts';
import {
	createListRule,
	createPositiveRule,
	createRecordRule,
	isElementId,
	isRecord
} from '../canvas/value-rules.ts';
import { listChildren, listMedia, type ClipboardContent } from './clipboard-content.ts';

export const CLIPBOARD_TYPE = 'application/vnd.rhemon.elements+json';
export const MAX_CLIPBOARD_LENGTH = 4 * 1024 * 1024;

const FORMAT = 'rhemon-elements';
const VERSION = 1;
const MAX_NESTING = 32;
const FORBIDDEN_KEYS: ReadonlySet<string> = new Set(['__proto__', 'constructor', 'prototype']);
const NULL_CHARACTER = '\0';
const MEDIA_ID_PATTERN = /^[0-9a-f]{8}(?:-[0-9a-f]{4}){3}-[0-9a-f]{12}$/;

const isRootList = createListRule(isElementId, 1, MAX_NODES);
const isCanvasWidth = createPositiveRule(MAX_FRAME_SIZE);

const isSource = createRecordRule({
	csl: (item) =>
		isRecord(item) &&
		typeof item.type === 'string' &&
		typeof item.title === 'string' &&
		item.title.trim() !== '' &&
		new TextEncoder().encode(JSON.stringify(item)).byteLength <= MAX_CSL_ITEM_BYTES
});

const isArrangement = createRecordRule({
	width: isCanvasWidth,
	frames: (frames) => isRecord(frames) && Object.values(frames).every(isCopyableFrame)
});

const isPayload = createRecordRule({
	format: (format) => format === FORMAT,
	version: (version) => version === VERSION,
	origin: isElementId,
	roots: isRootList,
	nodes: (nodes) => isRecord(nodes) && Object.keys(nodes).length <= MAX_NODES,
	sources: (sources) =>
		isRecord(sources) &&
		Object.keys(sources).length <= MAX_SOURCES &&
		Object.values(sources).every(isSource),
	arrangements: createRecordRule(
		{},
		{ compact: isArrangement, medium: isArrangement, wide: isArrangement }
	)
});

function isSafeText(text: string): boolean {
	return text.isWellFormed() && !text.includes(NULL_CHARACTER);
}

function isSafeValue(root: unknown): boolean {
	const pending = [{ value: root, depth: 0 }];
	for (let entry = pending.pop(); entry; entry = pending.pop()) {
		const { value, depth } = entry;
		if (typeof value === 'string' && !isSafeText(value)) return false;
		if (typeof value !== 'object' || value === null) continue;
		if (depth === MAX_NESTING) return false;
		for (const [key, child] of Object.entries(value)) {
			if (FORBIDDEN_KEYS.has(key) || !isSafeText(key)) return false;
			pending.push({ value: child, depth: depth + 1 });
		}
	}
	return true;
}

function parseJson(text: string): unknown {
	try {
		return JSON.parse(text);
	} catch {
		return undefined;
	}
}

function hasMatchingFrames(group: DocumentNode, child: DocumentNode): boolean {
	const frames = child.frames as Frames | undefined;
	return BREAKPOINTS.every((breakpoint) => {
		const placed = child.type !== 'connector';
		const free = resolveLayout(group, breakpoint)?.source === breakpoint;
		return (placed && free) === (frames?.[breakpoint] !== undefined);
	});
}

function isCompleteTree({ roots, nodes }: ClipboardContent): boolean {
	const visited = new Set<NodeId>();
	const pending = roots.map((id) => ({ id, depth: 1 }));
	for (let entry = pending.pop(); entry; entry = pending.pop()) {
		const { id, depth } = entry;
		if (visited.has(id) || !Object.hasOwn(nodes, id) || depth > MAX_TREE_DEPTH) return false;
		visited.add(id);
		const node = nodes[id];
		for (const child of listChildren(node)) {
			const childNode = Object.hasOwn(nodes, child) ? nodes[child] : undefined;
			if (!childNode || childNode.type === 'heading') return false;
			if (!hasMatchingFrames(node, childNode)) return false;
			pending.push({ id: child, depth: depth + 1 });
		}
	}
	return visited.size === Object.keys(nodes).length;
}

function hasAttachedConnectors({ nodes }: ClipboardContent): boolean {
	return Object.values(nodes).every((node) => {
		const connector = resolveConnector(node);
		return (
			!connector ||
			[connector.from, connector.to].every(
				(end) => Object.hasOwn(nodes, end.node) && isPlaceable(nodes[end.node])
			)
		);
	});
}

function hasArrangedRoots({ roots, nodes, arrangements }: ClipboardContent): boolean {
	const placed = roots.filter((id) => nodes[id].type !== 'connector');
	const listed = Object.values(arrangements);
	return (
		placed.length > 0 &&
		listed.length > 0 &&
		roots.every((id) => nodes[id].frames === undefined) &&
		listed.every(
			({ frames }) =>
				Object.keys(frames).length === placed.length &&
				placed.every((id) => Object.hasOwn(frames, id))
		)
	);
}

export function serializeClipboard(content: ClipboardContent): string {
	return JSON.stringify({ format: FORMAT, version: VERSION, ...content });
}

export function parseClipboard(text: string): ClipboardContent | undefined {
	if (text.length > MAX_CLIPBOARD_LENGTH) return undefined;
	const payload = parseJson(text);
	if (!isSafeValue(payload) || !isPayload(payload)) return undefined;
	const { origin, roots, nodes, sources, arrangements } = payload as ClipboardContent;
	if (!Object.values(nodes).every(isCopyableNode)) return undefined;
	if (!listMedia(Object.values(nodes)).every((id) => MEDIA_ID_PATTERN.test(id))) return undefined;
	const content: ClipboardContent = { origin, roots, nodes, sources, arrangements };
	const usable =
		isCompleteTree(content) && hasAttachedConnectors(content) && hasArrangedRoots(content);
	return usable ? content : undefined;
}
