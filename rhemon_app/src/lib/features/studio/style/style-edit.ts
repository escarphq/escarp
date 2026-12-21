// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';
import {
	acceptsStyleGroup,
	BACKGROUND_IMAGE_DEFAULTS,
	type StyleGroup
} from '#lib/features/documents/node-style.ts';
import {
	setNodeField,
	type Operation,
	type Transaction
} from '#lib/features/documents/operations.ts';
import type {
	ArticleDocument,
	AssetId,
	Background,
	BackgroundImage,
	Border,
	DocumentNode,
	NodeId,
	NodeStyle,
	Shadow,
	Typography
} from '#lib/features/documents/types.ts';

export interface SharedValue<Value> {
	value: Value | undefined;
	mixed: boolean;
}

export type StyleChange<Group extends StyleGroup> = (
	current: NodeStyle[Group],
	id: NodeId
) => NodeStyle[Group];

type Fields = Record<string, unknown>;

export const CLEARED_TYPOGRAPHY: Partial<Typography> = {
	font: undefined,
	size: undefined,
	weight: undefined,
	lineHeight: undefined,
	letterSpacing: undefined,
	align: undefined,
	paragraphSpacing: undefined,
	color: undefined
};

export const CLEARED_BACKGROUND: Partial<Background> = {
	color: undefined,
	gradient: undefined,
	image: undefined
};

const NO_DEFAULTS: Fields = {};
const SHADOW_DEFAULTS: Fields = { spread: 0 };

const GROUP_LABELS: Readonly<Record<StyleGroup, () => string>> = {
	typography: m.studio_history_change_typography,
	background: m.studio_history_change_background,
	border: m.studio_history_change_border,
	radius: m.studio_history_change_radius,
	padding: m.studio_history_change_padding,
	shadows: m.studio_history_change_shadows
};

function isFields(value: unknown): value is Fields {
	return typeof value === 'object' && value !== null && !Array.isArray(value);
}

function isSameJson(left: unknown, right: unknown): boolean {
	return JSON.stringify(left) === JSON.stringify(right);
}

function dropDefaults<Value extends object>(value: Value, defaults: Fields): Value | undefined {
	const kept = Object.entries(value).filter(
		([field, content]) => content !== undefined && content !== defaults[field]
	);
	return kept.length === 0 ? undefined : (Object.fromEntries(kept) as Value);
}

export function readStyle(node: DocumentNode | undefined): NodeStyle {
	return isFields(node?.style) ? node.style : {};
}

export function shareValue<Value>(values: readonly Value[]): SharedValue<Value> {
	const [first, ...others] = values;
	return others.every((value) => isSameJson(value, first))
		? { value: first, mixed: false }
		: { value: undefined, mixed: true };
}

export function patchTypography(
	current: Typography | undefined,
	patch: Partial<Typography>
): Typography | undefined {
	return dropDefaults({ ...current, ...patch }, NO_DEFAULTS);
}

export function patchBackground(
	current: Background | undefined,
	patch: Partial<Background>
): Background | undefined {
	return dropDefaults({ ...current, ...patch }, NO_DEFAULTS);
}

export function patchBackgroundImage(
	current: BackgroundImage,
	patch: Partial<BackgroundImage>
): BackgroundImage {
	return dropDefaults({ ...current, ...patch }, BACKGROUND_IMAGE_DEFAULTS) ?? current;
}

export function replaceBackgroundMedia(
	current: Background | undefined,
	media: AssetId
): Background | undefined {
	const image: BackgroundImage = current?.image
		? patchBackgroundImage(current.image, { media, x: undefined, y: undefined })
		: { media, fit: 'cover' };
	return patchBackground(current, { image });
}

export function patchBorder(current: Border, patch: Partial<Border>): Border {
	return dropDefaults({ ...current, ...patch }, NO_DEFAULTS) ?? current;
}

export function patchShadow(current: Shadow, patch: Partial<Shadow>): Shadow {
	return dropDefaults({ ...current, ...patch }, SHADOW_DEFAULTS) ?? current;
}

function isEmptyGroup(value: unknown): boolean {
	if (value === undefined || value === 0) return true;
	return Array.isArray(value) && value.length === 0;
}

export function replaceStyleGroup<Group extends StyleGroup>(
	style: NodeStyle,
	group: Group,
	value: NodeStyle[Group]
): NodeStyle | undefined {
	const next: NodeStyle = { ...style, [group]: isEmptyGroup(value) ? undefined : value };
	return dropDefaults(next, NO_DEFAULTS);
}

function changeStyles(
	document: ArticleDocument,
	ids: readonly NodeId[],
	group: StyleGroup,
	change: (style: NodeStyle, id: NodeId) => NodeStyle | undefined
): Operation[] {
	return ids.flatMap((id) => {
		if (!Object.hasOwn(document.nodes, id)) return [];
		const node = document.nodes[id];
		if (!acceptsStyleGroup(node, group)) return [];
		const next = change(readStyle(node), id);
		return isSameJson(next, node.style) ? [] : [setNodeField(id, 'style', next)];
	});
}

export function changeStyleGroup<Group extends StyleGroup>(
	document: ArticleDocument,
	ids: readonly NodeId[],
	group: Group,
	change: StyleChange<Group>
): Transaction {
	const operations = changeStyles(document, ids, group, (style, id) =>
		replaceStyleGroup(style, group, change(style[group], id))
	);
	return { label: GROUP_LABELS[group](), operations };
}

export function clearStyleGroups(
	document: ArticleDocument,
	ids: readonly NodeId[],
	[first, ...others]: readonly StyleGroup[]
): Transaction {
	const operations = changeStyles(document, ids, first, (style) =>
		[first, ...others].reduce<NodeStyle | undefined>(
			(cleared, group) => cleared && replaceStyleGroup(cleared, group, undefined),
			style
		)
	);
	return { label: m.studio_history_reset_style(), operations };
}
