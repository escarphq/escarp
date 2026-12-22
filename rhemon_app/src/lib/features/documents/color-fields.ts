// SPDX-License-Identifier: AGPL-3.0-only

import { resolveColor } from './colors.ts';
import { setNodeField, type Operation } from './operations.ts';
import type { ArticleDocument, DocumentNode, NodeId } from './types.ts';

const EVERY_ITEM = '*';

type ColorPath = readonly string[];

const STYLE_COLOR_PATHS: readonly ColorPath[] = [
	['style', 'typography', 'color'],
	['style', 'background', 'color'],
	['style', 'background', 'gradient', 'stops', EVERY_ITEM, 'color'],
	['style', 'border', 'color'],
	['style', 'shadows', EVERY_ITEM, 'color']
];

const PRESET_COLOR_PATHS: readonly ColorPath[] = STYLE_COLOR_PATHS.map((path) => [
	'stylePresets',
	EVERY_ITEM,
	...path
]);

const NODE_COLOR_PATHS: Readonly<Record<string, readonly ColorPath[]>> = {
	article: PRESET_COLOR_PATHS,
	profile: PRESET_COLOR_PATHS,
	shape: [['fill']],
	path: [['fill'], ['stroke', 'color']],
	connector: [['stroke', 'color']],
	table: [
		['rows', EVERY_ITEM, 'cells', EVERY_ITEM, 'fill'],
		['lines', 'color']
	],
	chart: [['series', EVERY_ITEM, 'color']]
};

const PALETTE_COLOR_PATH: ColorPath = ['palette', EVERY_ITEM, 'color'];

export interface DocumentColor {
	color: string;
	uses: number;
}

export interface ColorLocation {
	nodeId: NodeId;
	path: readonly (string | number)[];
	color: string;
}

function listColorPaths(node: DocumentNode): readonly ColorPath[] {
	return [...(NODE_COLOR_PATHS[node.type] ?? []), ...STYLE_COLOR_PATHS];
}

function isRecord(value: unknown): value is Record<string, unknown> {
	return typeof value === 'object' && value !== null && !Array.isArray(value);
}

function visitPath(
	value: unknown,
	path: ColorPath,
	trail: (string | number)[],
	found: (trail: readonly (string | number)[], color: string) => void
) {
	const [step, ...rest] = path;
	if (step === undefined) {
		const color = resolveColor(value);
		if (color !== undefined) found(trail, color);
		return;
	}
	if (step === EVERY_ITEM) {
		if (!Array.isArray(value)) return;
		value.forEach((item, index) => visitPath(item, rest, [...trail, index], found));
		return;
	}
	if (!isRecord(value) || !Object.hasOwn(value, step)) return;
	visitPath(value[step], rest, [...trail, step], found);
}

export function listColorLocations(document: ArticleDocument): ColorLocation[] {
	const locations: ColorLocation[] = [];
	for (const [nodeId, node] of Object.entries(document.nodes)) {
		for (const path of listColorPaths(node)) {
			visitPath(node, path, [], (trail, color) => locations.push({ nodeId, path: trail, color }));
		}
	}
	return locations;
}

export function listPaletteLocations(document: ArticleDocument): ColorLocation[] {
	const locations: ColorLocation[] = [];
	visitPath(document.nodes[document.root], PALETTE_COLOR_PATH, [], (path, color) =>
		locations.push({ nodeId: document.root, path, color })
	);
	return locations;
}

export function normalizeColor(color: string): string {
	return color.toLowerCase();
}

export function listDocumentColors(document: ArticleDocument): DocumentColor[] {
	const uses = new Map<string, number>();
	for (const { color } of listColorLocations(document)) {
		const key = normalizeColor(color);
		uses.set(key, (uses.get(key) ?? 0) + 1);
	}
	return [...uses]
		.map(([color, count]) => ({ color, uses: count }))
		.sort((a, b) => b.uses - a.uses);
}

function replaceAt(
	value: unknown,
	path: readonly (string | number)[],
	replacement: string
): unknown {
	const [step, ...rest] = path;
	if (step === undefined) return replacement;
	if (Array.isArray(value) && typeof step === 'number') {
		return value.map((item: unknown, index) =>
			index === step ? replaceAt(item, rest, replacement) : item
		);
	}
	if (!isRecord(value)) return value;
	return { ...value, [step]: replaceAt(value[step], rest, replacement) };
}

export function replaceColor(document: ArticleDocument, from: string, to: string): Operation[] {
	const target = normalizeColor(from);
	const changed = new Map<NodeId, Record<string, unknown>>();
	const locations = [...listColorLocations(document), ...listPaletteLocations(document)];
	for (const { nodeId, path, color } of locations) {
		if (normalizeColor(color) !== target) continue;
		const node = changed.get(nodeId) ?? { ...document.nodes[nodeId] };
		const [field, ...rest] = path;
		node[field] = replaceAt(node[field], rest, to);
		changed.set(nodeId, node);
	}
	return [...changed].flatMap(([nodeId, node]) =>
		Object.keys(node)
			.filter((field) => node[field] !== document.nodes[nodeId][field])
			.map((field) => setNodeField(nodeId, field, node[field]))
	);
}
