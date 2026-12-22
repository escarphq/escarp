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
		`pub const ${name}: RangeInclusive<[a-z0-9]+> = (-?[0-9_.e]+)..=([0-9_.e]+);`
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
		expect(limits.MAX_ALT_LENGTH).toBe(readCoreConstant('MAX_ALT_LENGTH'));
		expect(limits.MAX_TABLE_COLUMNS).toBe(readCoreConstant('MAX_TABLE_COLUMNS'));
		expect(limits.MAX_TABLE_ROWS).toBe(readCoreConstant('MAX_TABLE_ROWS'));
		expect(limits.MAX_CHART_CATEGORIES).toBe(readCoreConstant('MAX_CHART_CATEGORIES'));
		expect(limits.MAX_CHART_SERIES).toBe(readCoreConstant('MAX_CHART_SERIES'));
		expect(limits.MAX_CHART_TITLE_LENGTH).toBe(readCoreConstant('MAX_CHART_TITLE_LENGTH'));
		expect(limits.MAX_CHART_LABEL_LENGTH).toBe(readCoreConstant('MAX_CHART_LABEL_LENGTH'));
		expect(limits.MAX_CHART_UNIT_LENGTH).toBe(readCoreConstant('MAX_CHART_UNIT_LENGTH'));
		expect(limits.MAX_FORMULA_LENGTH).toBe(readCoreConstant('MAX_FORMULA_LENGTH'));
		expect(limits.MAX_INLINE_FORMULA_LENGTH).toBe(readCoreConstant('MAX_INLINE_MATH_LENGTH'));
		expect(limits.MAX_GRADIENT_STOPS).toBe(readCoreConstant('MAX_GRADIENT_STOPS'));
		expect(limits.MAX_SHADOWS).toBe(readCoreConstant('MAX_SHADOWS'));
		expect(limits.MAX_CHART_VALUE).toBe(readCoreRange('CHART_VALUE_RANGE')[1]);
		expect([limits.MIN_FRAME_Z, limits.MAX_FRAME_Z]).toEqual(readCoreRange('FRAME_Z_RANGE'));
		expect(limits.MAX_NODE_NAME_LENGTH).toBe(readCoreConstant('MAX_NODE_NAME_LENGTH'));
		expect(limits.MAX_PALETTE_SWATCHES).toBe(readCoreConstant('MAX_PALETTE_SWATCHES'));
		expect(limits.MAX_SWATCH_NAME_LENGTH).toBe(readCoreConstant('MAX_SWATCH_NAME_LENGTH'));
		expect(limits.MAX_STYLE_PRESETS).toBe(readCoreConstant('MAX_STYLE_PRESETS'));
		expect(limits.MAX_PRESET_NAME_LENGTH).toBe(readCoreConstant('MAX_PRESET_NAME_LENGTH'));
		expect([limits.MIN_COLUMN_GRID_COUNT, limits.MAX_COLUMN_GRID_COUNT]).toEqual(
			readCoreRange('COLUMN_GRID_COUNT_RANGE')
		);
	});
});
