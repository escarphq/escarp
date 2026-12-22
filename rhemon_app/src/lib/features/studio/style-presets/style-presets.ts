// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';
import { MAX_PRESET_NAME_LENGTH, MAX_STYLE_PRESETS } from '#lib/features/documents/limits.ts';
import {
	acceptsBackgroundColor,
	acceptsStyleGroup,
	STYLE_GROUPS,
	type StyleGroup
} from '#lib/features/documents/node-style.ts';
import {
	setNodeField,
	type Operation,
	type Transaction
} from '#lib/features/documents/operations.ts';
import { cleanName } from '#lib/features/documents/plain-text.ts';
import type {
	ArticleDocument,
	DocumentNode,
	KnownNodeType,
	NodeId,
	NodeStyle,
	StylePreset
} from '#lib/features/documents/types.ts';

type Fields = Record<string, unknown>;

export interface StyleLink {
	preset: StylePreset;
	modified: boolean;
}

const PRESETS_FIELD = 'stylePresets';
const HINT_FIELD = 'stylePreset';
const ROOT_TYPES: ReadonlySet<string> = new Set(['article', 'profile']);

function isFields(value: unknown): value is Fields {
	return typeof value === 'object' && value !== null && !Array.isArray(value);
}

function isStylePreset(value: unknown): value is StylePreset {
	return (
		isFields(value) &&
		typeof value.id === 'string' &&
		typeof value.name === 'string' &&
		isFields(value.style)
	);
}

function isSameValue(left: unknown, right: unknown): boolean {
	if (Array.isArray(left) || Array.isArray(right)) {
		return (
			Array.isArray(left) &&
			Array.isArray(right) &&
			left.length === right.length &&
			left.every((item, index) => isSameValue(item, right[index]))
		);
	}
	if (!isFields(left) || !isFields(right)) return left === right;
	const keys = Object.keys(left).filter((key) => left[key] !== undefined);
	return (
		keys.length === Object.keys(right).filter((key) => right[key] !== undefined).length &&
		keys.every((key) => Object.hasOwn(right, key) && isSameValue(left[key], right[key]))
	);
}

function isEmptyValue(value: unknown): boolean {
	if (value === undefined || value === 0) return true;
	if (Array.isArray(value)) return value.length === 0;
	return isFields(value) && Object.values(value).every((field) => field === undefined);
}

function listPresetGroups(node: DocumentNode): readonly StyleGroup[] {
	if (ROOT_TYPES.has(node.type)) return [];
	const groups = STYLE_GROUPS[node.type as KnownNodeType] ?? [];
	return groups.filter((group) => acceptsStyleGroup(node, group));
}

function isPresetBackgroundField(node: DocumentNode, field: string): boolean {
	if (field === 'image') return false;
	return field !== 'color' || acceptsBackgroundColor(node);
}

function mergeBackground(node: DocumentNode, target: unknown, source: unknown): Fields | undefined {
	const kept = Object.entries(isFields(target) ? target : {}).filter(
		([field]) => !isPresetBackgroundField(node, field)
	);
	const taken = Object.entries(isFields(source) ? source : {}).filter(([field]) =>
		isPresetBackgroundField(node, field)
	);
	const merged = [...kept, ...taken].filter(([, value]) => value !== undefined);
	return merged.length === 0 ? undefined : Object.fromEntries(merged);
}

function replacePresetParts(
	node: DocumentNode,
	target: NodeStyle | undefined,
	source: NodeStyle | undefined
): NodeStyle | undefined {
	const next: Fields = { ...target };
	for (const group of listPresetGroups(node)) {
		const value =
			group === 'background'
				? mergeBackground(node, target?.background, source?.background)
				: source?.[group];
		if (isEmptyValue(value)) delete next[group];
		else next[group] = value;
	}
	return Object.keys(next).length === 0 ? undefined : next;
}

function readNodeStyle(node: DocumentNode): NodeStyle | undefined {
	return isFields(node.style) ? node.style : undefined;
}

function restrictStyle(node: DocumentNode, style: NodeStyle | undefined): NodeStyle {
	return replacePresetParts(node, undefined, style) ?? {};
}

export function acceptsStylePreset(node: DocumentNode | undefined): boolean {
	return node !== undefined && listPresetGroups(node).length > 0;
}

export function readStylePresets(document: ArticleDocument): readonly StylePreset[] {
	const presets: unknown = document.nodes[document.root]?.[PRESETS_FIELD];
	return Array.isArray(presets) ? presets.filter(isStylePreset) : [];
}

export function findStylePreset(document: ArticleDocument, id: unknown): StylePreset | undefined {
	return readStylePresets(document).find((preset) => preset.id === id);
}

export function canCreateStylePreset(document: ArticleDocument): boolean {
	return readStylePresets(document).length < MAX_STYLE_PRESETS;
}

export function followsStylePreset(node: DocumentNode, preset: StylePreset): boolean {
	return isSameValue(restrictStyle(node, readNodeStyle(node)), restrictStyle(node, preset.style));
}

export function readStyleLink(
	document: ArticleDocument,
	node: DocumentNode | undefined
): StyleLink | undefined {
	if (!node || node.stylePreset === undefined) return undefined;
	const preset = findStylePreset(document, node.stylePreset);
	return preset && { preset, modified: !followsStylePreset(node, preset) };
}

export function countStylePresetUses(document: ArticleDocument): ReadonlyMap<string, number> {
	const uses = new Map<string, number>();
	for (const node of Object.values(document.nodes)) {
		if (typeof node.stylePreset !== 'string') continue;
		uses.set(node.stylePreset, (uses.get(node.stylePreset) ?? 0) + 1);
	}
	return uses;
}

export function suggestStylePresetName(document: ArticleDocument): string {
	const names = new Set(readStylePresets(document).map((preset) => preset.name));
	let number = 1;
	while (names.has(m.studio_style_presets_default_name({ number }))) number += 1;
	return m.studio_style_presets_default_name({ number });
}

function writePresets(document: ArticleDocument, presets: readonly StylePreset[]): Operation {
	return setNodeField(document.root, PRESETS_FIELD, presets.length === 0 ? undefined : presets);
}

function changeNodeStyle(
	document: ArticleDocument,
	id: NodeId,
	style: NodeStyle | undefined
): Operation[] {
	const current = document.nodes[id].style;
	return isSameValue(style, current) ? [] : [setNodeField(id, 'style', style)];
}

function changeHint(document: ArticleDocument, id: NodeId, hint: string | undefined): Operation[] {
	return document.nodes[id].stylePreset === hint ? [] : [setNodeField(id, HINT_FIELD, hint)];
}

function listStylable(document: ArticleDocument, ids: readonly NodeId[]): NodeId[] {
	return ids.filter(
		(id) => Object.hasOwn(document.nodes, id) && acceptsStylePreset(document.nodes[id])
	);
}

function followPreset(document: ArticleDocument, id: NodeId, preset: StylePreset): Operation[] {
	const node = document.nodes[id];
	return [
		...changeNodeStyle(document, id, replacePresetParts(node, readNodeStyle(node), preset.style)),
		...changeHint(document, id, preset.id)
	];
}

export function createStylePreset(
	document: ArticleDocument,
	sourceId: NodeId,
	name: string,
	createId: () => string
): Transaction {
	const label = m.studio_history_create_style_preset();
	const source = document.nodes[sourceId];
	const cleaned = cleanName(name, MAX_PRESET_NAME_LENGTH);
	if (!acceptsStylePreset(source) || !canCreateStylePreset(document) || cleaned === undefined) {
		return { label, operations: [] };
	}
	const preset: StylePreset = {
		id: createId(),
		name: cleaned,
		style: restrictStyle(source, readNodeStyle(source))
	};
	return {
		label,
		operations: [
			writePresets(document, [...readStylePresets(document), preset]),
			...changeHint(document, sourceId, preset.id)
		]
	};
}

export function applyStylePreset(
	document: ArticleDocument,
	ids: readonly NodeId[],
	presetId: string
): Transaction {
	const preset = findStylePreset(document, presetId);
	return {
		label: m.studio_history_apply_style_preset(),
		operations: preset
			? listStylable(document, ids).flatMap((id) => followPreset(document, id, preset))
			: []
	};
}

export function resetToStylePresets(
	document: ArticleDocument,
	ids: readonly NodeId[]
): Transaction {
	return {
		label: m.studio_history_reset_style_preset(),
		operations: listStylable(document, ids).flatMap((id) => {
			const preset = findStylePreset(document, document.nodes[id].stylePreset);
			return preset ? followPreset(document, id, preset) : [];
		})
	};
}

export function detachStylePresets(document: ArticleDocument, ids: readonly NodeId[]): Transaction {
	return {
		label: m.studio_history_detach_style_preset(),
		operations: ids.flatMap((id) =>
			Object.hasOwn(document.nodes, id) ? changeHint(document, id, undefined) : []
		)
	};
}

export function updateStylePreset(document: ArticleDocument, sourceId: NodeId): Transaction {
	const label = m.studio_history_update_style_preset();
	const source = document.nodes[sourceId];
	const current = findStylePreset(document, source?.stylePreset);
	if (!current) return { label, operations: [] };
	const style = replacePresetParts(source, current.style, readNodeStyle(source)) ?? {};
	if (isSameValue(style, current.style)) return { label, operations: [] };
	const updated: StylePreset = { ...current, style };
	const followers = Object.entries(document.nodes).flatMap(([id, node]) =>
		id !== sourceId && node.stylePreset === current.id && followsStylePreset(node, current)
			? followPreset(document, id, updated)
			: []
	);
	const presets = readStylePresets(document).map((preset) =>
		preset.id === current.id ? updated : preset
	);
	return { label, operations: [writePresets(document, presets), ...followers] };
}

export function renameStylePreset(
	document: ArticleDocument,
	presetId: string,
	name: string
): Transaction {
	const label = m.studio_history_rename_style_preset();
	const cleaned = cleanName(name, MAX_PRESET_NAME_LENGTH);
	const presets = readStylePresets(document);
	const current = presets.find((preset) => preset.id === presetId);
	if (!current || cleaned === undefined || cleaned === current.name) {
		return { label, operations: [] };
	}
	const renamed = presets.map((preset) =>
		preset.id === presetId ? { ...preset, name: cleaned } : preset
	);
	return { label, operations: [writePresets(document, renamed)] };
}

export function deleteStylePreset(document: ArticleDocument, presetId: string): Transaction {
	const label = m.studio_history_delete_style_preset();
	const presets = readStylePresets(document);
	if (!presets.some((preset) => preset.id === presetId)) return { label, operations: [] };
	const hints = Object.entries(document.nodes).flatMap(([id, node]) =>
		node.stylePreset === presetId ? [setNodeField(id, HINT_FIELD, undefined)] : []
	);
	return {
		label,
		operations: [
			writePresets(
				document,
				presets.filter((preset) => preset.id !== presetId)
			),
			...hints
		]
	};
}
