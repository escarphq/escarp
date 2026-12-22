// SPDX-License-Identifier: AGPL-3.0-only

import type { DocumentNode, KnownNodeType } from './types.ts';

export type ContentRole =
	| 'heading'
	| 'paragraph'
	| 'quote'
	| 'quoteAttribution'
	| 'listItem'
	| 'factLabel'
	| 'factValue'
	| 'caption'
	| 'cell';

export interface ElementContent {
	role: ContentRole;
	elementId: string | undefined;
	content: unknown;
}

const PRESENTATION_FIELDS: ReadonlySet<string> = new Set([
	'frames',
	'layouts',
	'style',
	'stylePreset'
]);

const PRESENTATION_FIELDS_BY_TYPE: Readonly<Partial<Record<KnownNodeType, ReadonlySet<string>>>> = {
	figure: new Set(['crop', 'fit']),
	table: new Set(['columns', 'lines']),
	shape: new Set(['shape', 'fill']),
	path: new Set(['width', 'height', 'points', 'closed', 'fill', 'stroke']),
	connector: new Set(['route', 'stroke', 'start', 'end', 'z'])
};

const CAPTIONED_NODE_TYPES: ReadonlySet<string> = new Set<KnownNodeType>([
	'figure',
	'table',
	'chart',
	'formula'
]);

function isRecord(value: unknown): value is Record<string, unknown> {
	return typeof value === 'object' && value !== null;
}

function listRecords(value: unknown): Record<string, unknown>[] {
	return Array.isArray(value) ? value.filter(isRecord) : [];
}

function describeContent(
	role: ContentRole,
	element: Record<string, unknown>,
	content: unknown
): ElementContent {
	return { role, elementId: typeof element.id === 'string' ? element.id : undefined, content };
}

function listBlockContents(block: Record<string, unknown>): ElementContent[] {
	if (block.type === 'paragraph') return [describeContent('paragraph', block, block.content)];
	if (block.type === 'quote') {
		const quote = describeContent('quote', block, block.content);
		return block.attribution === undefined
			? [quote]
			: [quote, describeContent('quoteAttribution', block, block.attribution)];
	}
	if (block.type !== 'list') return [];
	return listRecords(block.items).map((item) => describeContent('listItem', item, item.content));
}

function listOwnContents(node: DocumentNode): ElementContent[] {
	switch (node.type) {
		case 'heading':
			return [{ role: 'heading', elementId: undefined, content: node.content }];
		case 'text':
			return listRecords(node.blocks).flatMap(listBlockContents);
		case 'facts':
			return listRecords(node.entries).flatMap((entry) => [
				describeContent('factLabel', entry, entry.label),
				describeContent('factValue', entry, entry.value)
			]);
		case 'table':
			return listRecords(node.rows)
				.flatMap((row) => listRecords(row.cells))
				.map((cell) => describeContent('cell', cell, cell.content));
		default:
			return [];
	}
}

export function hasCaptionField(node: DocumentNode): boolean {
	return CAPTIONED_NODE_TYPES.has(node.type);
}

export function listElementContents(node: DocumentNode): ElementContent[] {
	const contents = listOwnContents(node);
	if (!hasCaptionField(node) || node.caption === undefined) return contents;
	return [{ role: 'caption', elementId: undefined, content: node.caption }, ...contents];
}

export function listInlineContents(node: DocumentNode): unknown[] {
	return listElementContents(node).map(({ content }) => content);
}

export function isPresentationField(nodeType: string, field: string): boolean {
	const own = PRESENTATION_FIELDS_BY_TYPE[nodeType as KnownNodeType];
	return PRESENTATION_FIELDS.has(field) || (own?.has(field) ?? false);
}
