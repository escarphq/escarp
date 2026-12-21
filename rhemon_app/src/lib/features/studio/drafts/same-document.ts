// SPDX-License-Identifier: AGPL-3.0-only

import type { ArticleDocument } from '#lib/features/documents/types.ts';

type Fields = Record<string, unknown>;

const OMITTED_DEFAULTS: ReadonlyMap<string, (value: unknown) => boolean> = new Map([
	['marks', isEmpty],
	['caption', isEmpty],
	['frames', isEmpty],
	['layouts', isEmpty],
	['sources', isEmpty],
	['rotation', (value: unknown) => value === 0],
	['decorative', (value: unknown) => value === false],
	['alt', (value: unknown) => value === '']
]);

function isFields(value: unknown): value is Fields {
	return typeof value === 'object' && value !== null && !Array.isArray(value);
}

function isEmpty(value: unknown): boolean {
	if (Array.isArray(value)) return value.length === 0;
	return isFields(value) && Object.keys(value).length === 0;
}

function isOmittable(key: string, value: unknown): boolean {
	return value === undefined || (OMITTED_DEFAULTS.get(key)?.(value) ?? false);
}

function isSameFields(left: Fields, right: Fields): boolean {
	const keys = new Set([...Object.keys(left), ...Object.keys(right)]);
	for (const key of keys) {
		const inLeft = Object.hasOwn(left, key);
		const inRight = Object.hasOwn(right, key);
		if (inLeft && inRight && isSameValue(left[key], right[key])) continue;
		const leftOmittable = !inLeft || isOmittable(key, left[key]);
		const rightOmittable = !inRight || isOmittable(key, right[key]);
		if (!leftOmittable || !rightOmittable) return false;
	}
	return true;
}

export function isSameValue(left: unknown, right: unknown): boolean {
	if (left === right) return true;
	if (Array.isArray(left) && Array.isArray(right)) {
		return left.length === right.length && left.every((value, i) => isSameValue(value, right[i]));
	}
	return isFields(left) && isFields(right) && isSameFields(left, right);
}

export function isSameDocument(left: ArticleDocument, right: ArticleDocument): boolean {
	return isSameFields(left, right);
}
