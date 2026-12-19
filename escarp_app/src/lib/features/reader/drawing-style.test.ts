// SPDX-License-Identifier: AGPL-3.0-only

import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { BREAKPOINTS } from '#lib/features/documents/layout.ts';

const layoutStyles = readSource('./article-layout.css');
const pathSource = readSource('./nodes/Path.svelte');

function readSource(path: string): string {
	return readFileSync(new URL(path, import.meta.url), 'utf8').replaceAll('\r\n', '\n');
}

function readRule(selector: string): string {
	const start = layoutStyles.indexOf(`${selector} {`);
	return start === -1 ? '' : layoutStyles.slice(start, layoutStyles.indexOf('}', start));
}

describe('drawing styles', () => {
	it('lets placed drawings shrink to frames flatter than the drawing', () => {
		expect(readRule('\n.article-document .frame-path')).toContain(
			'grid-template-rows: minmax(0, 1fr)'
		);
	});

	it('keeps drawings near their box and lets clicks pass through', () => {
		expect(pathSource).toContain(
			'clip-path: inset(max(var(--stroke-size) / -2, -1 * var(--space-7)))'
		);
		expect(readRule('\n.article-document .frame-path')).toContain('pointer-events: none');
	});

	it('never clips other elements because of a drawing', () => {
		expect(layoutStyles).not.toMatch(/:has\([^)]*frame-path/);
		expect(readRule('\n.article-document .canvas')).not.toContain('overflow');
	});

	it.each(BREAKPOINTS)('shares the width of an auto layout row with its siblings on %s', (name) => {
		const rule = readRule(
			`.article-document .designed .group-auto-${name} > .group-canvas > .frame-path`
		);

		expect(rule).toContain('max-inline-size: max-content');
		expect(rule).not.toContain('flex:');
	});
});
