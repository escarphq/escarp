// SPDX-License-Identifier: AGPL-3.0-only

import type { TextOperation, TextSegment } from './api.ts';

export type TextPart =
	{ kind: 'segment'; segment: TextSegment } | { kind: 'unchanged'; text: string };

export interface TextParagraph {
	parts: TextPart[];
	breakOperation: Exclude<TextOperation, 'equal'> | null;
}

export type TextBlock =
	| { kind: 'paragraph'; paragraph: TextParagraph }
	| { kind: 'unchanged'; paragraphs: TextParagraph[] };

interface Line {
	segments: TextSegment[];
	breakOperation: TextOperation;
}

export const CONTEXT_LENGTH = 120;
const MIN_COLLAPSED_LENGTH = 200;
const WHITESPACE = /\s/u;

export function buildTextBlocks(segments: readonly TextSegment[]): TextBlock[] {
	const lines = splitLines(segments);
	const changed = lines.map(isChanged);
	const hasChange = changed.includes(true);
	const blocks: TextBlock[] = [];
	let collapsed: Line[] = [];

	function closeCollapsed() {
		const length = collapsed.reduce((total, line) => total + measureLine(line), 0);
		if (length < MIN_COLLAPSED_LENGTH) {
			for (const line of collapsed) blocks.push(showLine(line));
		} else {
			blocks.push({ kind: 'unchanged', paragraphs: collapsed.map(toCompleteParagraph) });
		}
		collapsed = [];
	}

	lines.forEach((line, index) => {
		const visible = hasChange
			? changed[index] || changed[index - 1] || changed[index + 1]
			: index === 0;
		if (!visible) {
			collapsed.push(line);
			return;
		}
		closeCollapsed();
		blocks.push(showLine(line));
	});
	closeCollapsed();
	return blocks;
}

export function hasTextChange(segments: readonly TextSegment[]): boolean {
	return segments.some(({ operation }) => operation !== 'equal');
}

function splitLines(segments: readonly TextSegment[]): Line[] {
	const lines: Line[] = [];
	let current: TextSegment[] = [];

	function closeLine(breakOperation: TextOperation) {
		if (current.length > 0 || breakOperation !== 'equal') {
			lines.push({ segments: current, breakOperation });
		}
		current = [];
	}

	for (const segment of segments) {
		if (segment.kind !== 'text') {
			current.push(segment);
			continue;
		}
		segment.text.split('\n').forEach((text, index) => {
			if (index > 0) closeLine(segment.operation);
			if (text !== '') current.push({ ...segment, text });
		});
	}
	closeLine('equal');
	return lines;
}

function isChanged({ segments, breakOperation }: Line): boolean {
	return breakOperation !== 'equal' || hasTextChange(segments);
}

function measureLine({ segments }: Line): number {
	return segments.reduce(
		(total, segment) => total + (segment.kind === 'text' ? segment.text.length : 1),
		0
	);
}

function showLine(line: Line): TextBlock {
	return {
		kind: 'paragraph',
		paragraph: {
			parts: line.segments.flatMap(shortenSegment),
			breakOperation: findBreakOperation(line)
		}
	};
}

function toCompleteParagraph({ segments }: Line): TextParagraph {
	return {
		parts: segments.map((segment) => ({ kind: 'segment', segment })),
		breakOperation: null
	};
}

function findBreakOperation({ segments, breakOperation }: Line): TextParagraph['breakOperation'] {
	if (breakOperation === 'equal') return null;
	const isWholeLine =
		segments.length > 0 && segments.every(({ operation }) => operation === breakOperation);
	return isWholeLine ? null : breakOperation;
}

function shortenSegment(segment: TextSegment): TextPart[] {
	const whole: TextPart = { kind: 'segment', segment };
	if (segment.kind !== 'text' || segment.operation !== 'equal') return [whole];
	const { text } = segment;
	const start = findBoundary(text, CONTEXT_LENGTH);
	const end = findBoundary(text, text.length - CONTEXT_LENGTH);
	if (end - start < MIN_COLLAPSED_LENGTH) return [whole];
	return [
		{ kind: 'segment', segment: { ...segment, text: text.slice(0, start) } },
		{ kind: 'unchanged', text: text.slice(start, end) },
		{ kind: 'segment', segment: { ...segment, text: text.slice(end) } }
	];
}

function findBoundary(text: string, position: number): number {
	const limit = Math.max(0, position - CONTEXT_LENGTH / 2);
	for (let index = position; index > limit; index -= 1) {
		if (WHITESPACE.test(text[index])) return index;
	}
	return isLowSurrogate(text, position) ? position - 1 : position;
}

function isLowSurrogate(text: string, index: number): boolean {
	return /[\uDC00-\uDFFF]/.test(text.charAt(index));
}
