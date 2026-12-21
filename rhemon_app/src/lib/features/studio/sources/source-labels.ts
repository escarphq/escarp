// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';
import type { CslItem, CslName } from '#lib/features/documents/types.ts';

const MANY_NAMES = 3;

function readText(value: unknown): string | undefined {
	if (typeof value === 'number' && Number.isFinite(value)) return String(value);
	if (typeof value !== 'string') return undefined;
	const text = value.trim();
	return text === '' ? undefined : text;
}

function readNames(names: unknown): string[] {
	if (!Array.isArray(names)) return [];
	return names.flatMap((name: CslName) => {
		const text = readText(name?.literal) ?? readText(name?.family) ?? readText(name?.given);
		return text === undefined ? [] : [text];
	});
}

function formatNameList(names: readonly string[]): string | undefined {
	if (names.length === 0) return undefined;
	if (names.length >= MANY_NAMES) return m.studio_source_et_al({ name: names[0] });
	return names.join(' & ');
}

function readYear(item: CslItem): string | undefined {
	const year: unknown = item.issued?.['date-parts']?.[0]?.[0];
	return readText(year) ?? readText(item.issued?.literal) ?? readText(item.issued?.raw);
}

export function describeSourceByline(item: CslItem): string {
	const contributors =
		formatNameList(readNames(item.author)) ??
		formatNameList(readNames(item.editor)) ??
		readText(item['container-title']) ??
		readText(item.publisher);
	return [contributors, readYear(item)].filter(Boolean).join(', ');
}

export function describeSourceTitle(item: CslItem): string {
	return readText(item.title) ?? m.studio_source_untitled();
}
