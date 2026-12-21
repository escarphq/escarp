// SPDX-License-Identifier: AGPL-3.0-only

type Fields = ReadonlySet<string>;

const INLINE_FIELDS: ReadonlyMap<unknown, Fields> = new Map([
	['text', new Set(['type', 'text', 'marks'])],
	['citation', new Set(['type', 'id', 'sources', 'locator'])],
	['math', new Set(['type', 'tex', 'alt'])]
]);

const MARK_FIELDS: ReadonlyMap<unknown, Fields> = new Map([
	['strong', new Set(['type'])],
	['emphasis', new Set(['type'])],
	['code', new Set(['type'])],
	['subscript', new Set(['type'])],
	['superscript', new Set(['type'])],
	['link', new Set(['type', 'href'])]
]);

export function hasOnlyFields(value: unknown, fields: Fields | undefined): boolean {
	return (
		typeof value === 'object' &&
		value !== null &&
		fields !== undefined &&
		Object.keys(value).every((field) => fields.has(field))
	);
}

function isKnownElement(value: unknown, kinds: ReadonlyMap<unknown, Fields>): boolean {
	return hasOnlyFields(value, kinds.get((value as { type?: unknown } | null)?.type));
}

function isCopyableInline(inline: unknown): boolean {
	if (!isKnownElement(inline, INLINE_FIELDS)) return false;
	const { marks } = inline as { marks?: unknown };
	return !Array.isArray(marks) || marks.every((mark) => isKnownElement(mark, MARK_FIELDS));
}

export function isCopyableContent(content: unknown): boolean {
	return !Array.isArray(content) || content.every(isCopyableInline);
}
