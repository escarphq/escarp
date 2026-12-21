// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';
import { resolveColor } from '#lib/features/documents/colors.ts';
import {
	acceptsBackgroundColor,
	acceptsStyleGroup,
	resolveNodeStyle,
	STYLE_GROUPS,
	type StyleGroup
} from '#lib/features/documents/node-style.ts';
import {
	setNodeField,
	type Operation,
	type Transaction
} from '#lib/features/documents/operations.ts';
import { resolvePath } from '#lib/features/documents/paths.ts';
import type {
	ArticleDocument,
	Background,
	DocumentNode,
	KnownNodeType,
	NodeId,
	NodeStyle,
	Stroke
} from '#lib/features/documents/types.ts';
import {
	CLEARED_BACKGROUND,
	CLEARED_TYPOGRAPHY,
	patchBackground,
	patchBackgroundImage,
	patchBorder,
	patchShadow,
	patchTypography,
	readStyle,
	replaceStyleGroup
} from './style-edit.ts';

type Paint =
	| { type: 'shape'; fill: string | undefined }
	| { type: 'path'; fill: string | undefined; stroke: Stroke | undefined };

export interface CopiedStyle {
	groups: readonly StyleGroup[];
	style: NodeStyle;
	paint: Paint | undefined;
}

function copyBackground(node: DocumentNode): Background | undefined {
	const { background } = resolveNodeStyle(node);
	if (!background) return undefined;
	const { color, gradient, image } = background;
	return patchBackground(undefined, {
		color,
		gradient: gradient && { ...gradient, stops: gradient.stops.map((stop) => ({ ...stop })) },
		image: image && patchBackgroundImage({ ...image }, {})
	});
}

function copyPaint(node: DocumentNode): Paint | undefined {
	if (node.type === 'shape') return { type: 'shape', fill: resolveColor(node.fill) };
	const path = node.type === 'path' ? resolvePath(node) : undefined;
	return path && { type: 'path', fill: path.fill, stroke: path.stroke };
}

export function copyStyle(node: DocumentNode): CopiedStyle | undefined {
	const accepted = STYLE_GROUPS[node.type as KnownNodeType];
	if (!accepted) return undefined;
	const { typography, border, radius, padding, shadows } = resolveNodeStyle(node);
	return {
		groups: accepted.filter((group) => acceptsStyleGroup(node, group)),
		style: {
			typography: typography && patchTypography(undefined, { ...typography }),
			background: copyBackground(node),
			border:
				border &&
				patchBorder(
					{ color: border.color, width: border.width },
					{ line: border.line === 'solid' ? undefined : border.line }
				),
			radius,
			padding,
			shadows: shadows.map((shadow) => patchShadow({ ...shadow }, {}))
		},
		paint: copyPaint(node)
	};
}

function mergeGroup(node: DocumentNode, style: NodeStyle, copied: NodeStyle, group: StyleGroup) {
	if (group === 'typography') {
		return patchTypography(style.typography, { ...CLEARED_TYPOGRAPHY, ...copied.typography });
	}
	if (group !== 'background') return copied[group];
	const background = patchBackground(style.background, {
		...CLEARED_BACKGROUND,
		...copied.background
	});
	return acceptsBackgroundColor(node)
		? background
		: patchBackground(background, { color: undefined });
}

function pastePaint(id: NodeId, node: DocumentNode, paint: Paint | undefined): Operation[] {
	if (!paint || paint.type !== node.type) return [];
	if (paint.type === 'shape') {
		return paint.fill === undefined ? [] : [setNodeField(id, 'fill', paint.fill)];
	}
	return [
		setNodeField(id, 'stroke', paint.stroke),
		...(node.closed === true ? [setNodeField(id, 'fill', paint.fill)] : [])
	];
}

export function pasteStyle(
	document: ArticleDocument,
	ids: readonly NodeId[],
	copied: CopiedStyle
): Transaction {
	const operations = ids.flatMap((id) => {
		const node = document.nodes[id];
		const groups = copied.groups.filter((group) => acceptsStyleGroup(node, group));
		const style = groups.reduce<NodeStyle>(
			(current, group) =>
				replaceStyleGroup(current, group, mergeGroup(node, current, copied.style, group)) ?? {},
			readStyle(node)
		);
		const next = Object.keys(style).length === 0 ? undefined : style;
		const styled =
			JSON.stringify(next) === JSON.stringify(node.style) ? [] : [setNodeField(id, 'style', next)];
		return [...styled, ...pastePaint(id, node, copied.paint)];
	});
	return { label: m.studio_command_paste_style(), operations };
}
