// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import type { Diagnostic } from '../checks/diagnostics.ts';
import { listSelectionIssues } from './issues.ts';
import { formatAspectRatio } from './media-size.ts';
import { listPlannedContent, listPlannedDesign } from './planned.ts';
import { resolveSelectionKind } from './selection-kind.ts';
import { formatBlockCount, formatWordCount, summarizeTextBlocks } from './text-summary.ts';

describe('summarizeTextBlocks', () => {
	it('counts paragraphs, lists and words of known blocks', () => {
		const summary = summarizeTextBlocks([
			{ id: 'a', type: 'paragraph', content: [{ type: 'text', text: 'Coarse grained rock' }] },
			{
				id: 'b',
				type: 'list',
				ordered: false,
				items: [{ id: 'c', content: [{ type: 'text', text: 'Quartz' }] }]
			},
			{ id: 'd', type: 'table' }
		]);
		expect(summary).toEqual({ paragraphs: 1, quotes: 0, lists: 1, words: 4 });
		expect(formatBlockCount(summary)).toBe('1 paragraph, 1 list');
		expect(formatWordCount(summary.words)).toBe('4 words');
	});

	it('describes text without blocks', () => {
		expect(formatBlockCount(summarizeTextBlocks([]))).toBe('No blocks');
	});
});

describe('formatAspectRatio', () => {
	it('reduces simple ratios and falls back to decimals', () => {
		expect(formatAspectRatio(1200, 800)).toBe('3:2');
		expect(formatAspectRatio(1000, 333)).toBe('3.00:1');
		expect(formatAspectRatio(0, 10)).toBeUndefined();
	});
});

describe('resolveSelectionKind', () => {
	it('distinguishes single, unknown and mixed kinds', () => {
		const shape = { type: 'shape', shape: 'ellipse', fill: '#000000' } as const;
		expect(resolveSelectionKind([shape, shape])).toBe('shape');
		expect(resolveSelectionKind([{ type: 'widget' }])).toBe('unknown');
		expect(resolveSelectionKind([shape, { type: 'heading', content: [] }])).toBe('mixed');
	});
});

describe('planned features', () => {
	it('only lists features relevant to the selection', () => {
		expect(listPlannedDesign('shape').map((feature) => feature.title)).toContain('Stroke');
		expect(listPlannedDesign('mixed')).toEqual([]);
		expect(listPlannedContent('facts').map((feature) => feature.title)).toEqual(['Data bindings']);
		expect(listPlannedContent('shape')).toEqual([]);
	});
});

describe('listSelectionIssues', () => {
	it('keeps diagnostics of selected nodes only', () => {
		const diagnostics: Diagnostic[] = [
			{ id: 'a', severity: 'error', message: 'A', nodeId: 'one' },
			{ id: 'b', severity: 'warning', message: 'B', nodeId: 'two' },
			{ id: 'c', severity: 'info', message: 'C' }
		];
		expect(listSelectionIssues(diagnostics, ['two']).map((diagnostic) => diagnostic.id)).toEqual([
			'b'
		]);
	});
});
