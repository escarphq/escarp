// SPDX-License-Identifier: AGPL-3.0-only

import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import {
	BREAKPOINT_RANGES,
	describeBreakpointRange,
	describeCanvasWidthMismatch,
	findBreakpointForWidth,
	findCanvasWidthMismatch
} from './breakpoints.ts';

const PIXELS_PER_REM = 16;
const ARTICLE_LAYOUT_CSS = new URL('../../reader/article-layout.css', import.meta.url);

function listContainerQueryWidths(css: string): number[] {
	const queries = css.match(/@container article-document \([^{]*\)/g) ?? [];
	const widths = queries.flatMap((query) =>
		[...query.matchAll(/([\d.]+)rem/g)].map((match) => Number(match[1]) * PIXELS_PER_REM)
	);
	return [...new Set(widths)].sort((a, b) => a - b);
}

describe('breakpoint ranges', () => {
	it('match the container queries in reader/article-layout.css', () => {
		const boundaries = Object.values(BREAKPOINT_RANGES)
			.map((range) => range.min)
			.filter((min) => min > 0);

		expect(listContainerQueryWidths(readFileSync(ARTICLE_LAYOUT_CSS, 'utf8'))).toEqual(boundaries);
	});

	it('assigns widths to the breakpoint whose range contains them', () => {
		expect(findBreakpointForWidth(375)).toBe('compact');
		expect(findBreakpointForWidth(639.5)).toBe('compact');
		expect(findBreakpointForWidth(640)).toBe('medium');
		expect(findBreakpointForWidth(1023)).toBe('medium');
		expect(findBreakpointForWidth(1024)).toBe('wide');
	});

	it('describes each range in pixels', () => {
		expect(describeBreakpointRange('compact')).toBe('below 640 px');
		expect(describeBreakpointRange('medium')).toBe('640–1023 px');
		expect(describeBreakpointRange('wide')).toBe('from 1024 px');
	});
});

describe('findCanvasWidthMismatch', () => {
	it('accepts canvas widths inside their range', () => {
		expect(findCanvasWidthMismatch('wide', 1200)).toBeUndefined();
		expect(findCanvasWidthMismatch('medium', 800)).toBeUndefined();
		expect(findCanvasWidthMismatch('compact', 375)).toBeUndefined();
	});

	it('names the breakpoint a mismatching canvas renders as', () => {
		const narrowDesktop = findCanvasWidthMismatch('wide', 900);
		expect(narrowDesktop).toEqual({
			breakpoint: 'wide',
			width: 900,
			direction: 'below',
			renderedAs: 'medium'
		});
		expect(describeCanvasWidthMismatch(narrowDesktop!)).toBe(
			'Desktop canvas is 900 px wide, below the Desktop range (from 1024 px). It renders as Tablet.'
		);
		expect(describeCanvasWidthMismatch(findCanvasWidthMismatch('compact', 700)!)).toBe(
			'Mobile canvas is 700 px wide, above the Mobile range (below 640 px). It renders as Tablet.'
		);
		expect(findCanvasWidthMismatch('medium', 1100)).toMatchObject({
			direction: 'above',
			renderedAs: 'wide'
		});
		expect(findCanvasWidthMismatch('medium', 600)).toMatchObject({
			direction: 'below',
			renderedAs: 'compact'
		});
	});
});
