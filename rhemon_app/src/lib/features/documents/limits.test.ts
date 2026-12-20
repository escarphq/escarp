// SPDX-License-Identifier: AGPL-3.0-only

import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import * as limits from './limits.ts';

const CORE_LIMITS = readFileSync(
	new URL('../../../../../rhemon_core/src/document/limits.rs', import.meta.url),
	'utf8'
);

function readCoreConstant(name: string): number {
	const match = new RegExp(`pub const ${name}: [a-z0-9]+ = ([0-9_]+);`).exec(CORE_LIMITS);
	if (!match) throw new Error(`${name} is missing from the core limits`);
	return Number(match[1].replaceAll('_', ''));
}

function readCoreRange(name: string): [number, number] {
	const match = new RegExp(
		`pub const ${name}: RangeInclusive<[a-z0-9]+> = (-?[0-9_.]+)..=([0-9_.]+);`
	).exec(CORE_LIMITS);
	if (!match) throw new Error(`${name} is missing from the core limits`);
	return [Number(match[1].replaceAll('_', '')), Number(match[2].replaceAll('_', ''))];
}

describe('document limits', () => {
	it('match the limits of the core', () => {
		expect(limits.MAX_NODES).toBe(readCoreConstant('MAX_NODES'));
		expect(limits.MAX_CONTENT_ITEMS).toBe(readCoreConstant('MAX_CONTENT_ITEMS'));
		expect(limits.MAX_INLINE_ELEMENTS).toBe(readCoreConstant('MAX_INLINE_ELEMENTS'));
		expect(limits.MAX_TEXT_RUN_LENGTH).toBe(readCoreConstant('MAX_TEXT_RUN_LENGTH'));
		expect(limits.MAX_SECTION_DEPTH).toBe(readCoreConstant('MAX_SECTION_DEPTH'));
		expect(limits.MAX_TREE_DEPTH).toBe(readCoreConstant('MAX_TREE_DEPTH'));
		expect([limits.MIN_FRAME_Z, limits.MAX_FRAME_Z]).toEqual(readCoreRange('FRAME_Z_RANGE'));
	});
});
