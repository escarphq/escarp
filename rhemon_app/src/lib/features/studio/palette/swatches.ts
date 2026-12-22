// SPDX-License-Identifier: AGPL-3.0-only

import { normalizeColor, replaceColor } from '#lib/features/documents/color-fields.ts';
import { resolveColor } from '#lib/features/documents/colors.ts';
import { MAX_PALETTE_SWATCHES, MAX_SWATCH_NAME_LENGTH } from '#lib/features/documents/limits.ts';
import { setNodeField, type Operation } from '#lib/features/documents/operations.ts';
import { cleanName } from '#lib/features/documents/plain-text.ts';
import type { ArticleDocument, NodeId, Swatch } from '#lib/features/documents/types.ts';

function isSwatch(value: unknown): value is Swatch {
	if (typeof value !== 'object' || value === null) return false;
	const { id, color } = value as Record<string, unknown>;
	return typeof id === 'string' && resolveColor(color) !== undefined;
}

export function readPalette(document: ArticleDocument): readonly Swatch[] {
	const root = document.nodes[document.root];
	const palette: unknown = root.type === 'article' || root.type === 'profile' ? root.palette : [];
	return Array.isArray(palette) ? palette.filter(isSwatch) : [];
}

export function findSavedSwatch(document: ArticleDocument, color: string): Swatch | undefined {
	const target = normalizeColor(color);
	return readPalette(document).find((swatch) => normalizeColor(swatch.color) === target);
}

export function canSaveSwatch(document: ArticleDocument): boolean {
	return readPalette(document).length < MAX_PALETTE_SWATCHES;
}

function writePalette(document: ArticleDocument, palette: readonly Swatch[]): Operation {
	return setNodeField(document.root, 'palette', palette.length === 0 ? undefined : palette);
}

export function saveSwatch(
	document: ArticleDocument,
	color: string,
	createId: () => NodeId
): Operation[] {
	if (!canSaveSwatch(document) || findSavedSwatch(document, color)) return [];
	return [writePalette(document, [...readPalette(document), { id: createId(), color }])];
}

export function removeSwatch(document: ArticleDocument, id: NodeId): Operation[] {
	const palette = readPalette(document);
	if (!palette.some((swatch) => swatch.id === id)) return [];
	return [
		writePalette(
			document,
			palette.filter((swatch) => swatch.id !== id)
		)
	];
}

export function renameSwatch(document: ArticleDocument, id: NodeId, name: string): Operation[] {
	const palette = readPalette(document);
	const current = palette.find((swatch) => swatch.id === id);
	if (!current) return [];
	const next = cleanName(name, MAX_SWATCH_NAME_LENGTH);
	if (next === current.name) return [];
	const renamed = palette.map((swatch) => {
		if (swatch.id !== id) return swatch;
		const copy: Swatch = { ...swatch };
		if (next === undefined) delete copy.name;
		else copy.name = next;
		return copy;
	});
	return [writePalette(document, renamed)];
}

export function recolorSwatch(document: ArticleDocument, id: NodeId, color: string): Operation[] {
	const palette = readPalette(document);
	const current = palette.find((swatch) => swatch.id === id);
	if (!current || normalizeColor(current.color) === normalizeColor(color)) return [];
	const uses = replaceColor(document, current.color, color).filter(
		(operation) =>
			!(
				operation.type === 'setNodeField' &&
				operation.nodeId === document.root &&
				operation.field === 'palette'
			)
	);
	const recolored = palette.map((swatch) => (swatch.id === id ? { ...swatch, color } : swatch));
	return [...uses, writePalette(document, recolored)];
}
