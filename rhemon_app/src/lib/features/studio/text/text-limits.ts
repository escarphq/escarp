// SPDX-License-Identifier: AGPL-3.0-only

import type { Node as EditorNode } from 'prosemirror-model';
import {
	MAX_INLINE_ELEMENTS,
	MAX_INLINE_FORMULA_LENGTH,
	MAX_TEXT_RUN_LENGTH
} from '#lib/features/documents/limits.ts';
import { isLongerThan } from '#lib/features/documents/plain-text.ts';
import type { MathInline } from '#lib/features/documents/types.ts';
import type { DocumentLimitKind } from '../core/document-limits.ts';

interface TextMeasurement {
	longestRun: number;
	mostInlines: number;
	items: number;
	longFormulas: number;
}

function measureText(document: EditorNode): TextMeasurement {
	const measurement = {
		longestRun: 0,
		mostInlines: document.isTextblock ? document.childCount : 0,
		items: 0,
		longFormulas: 0
	};
	document.descendants((node, _position, parent) => {
		if (node.isText) {
			const text = node.text ?? '';
			if (text.length > MAX_TEXT_RUN_LENGTH) {
				measurement.longestRun = Math.max(measurement.longestRun, [...text].length);
			}
			return false;
		}
		if (node.type.name === 'math') {
			const { tex } = node.attrs.data as MathInline;
			if (isLongerThan(tex, MAX_INLINE_FORMULA_LENGTH)) measurement.longFormulas += 1;
			return false;
		}
		if (node.isTextblock) {
			measurement.mostInlines = Math.max(measurement.mostInlines, node.childCount);
		}
		if (node.isBlock && (parent === document || node.type.name === 'listItem')) {
			measurement.items += 1;
		}
		return true;
	});
	return measurement;
}

export function findTextLimitProblem(
	before: EditorNode,
	after: EditorNode,
	itemBudget: number
): DocumentLimitKind | undefined {
	const next = measureText(after);
	const withinLimits =
		next.longestRun <= MAX_TEXT_RUN_LENGTH &&
		next.mostInlines <= MAX_INLINE_ELEMENTS &&
		next.items <= itemBudget &&
		next.longFormulas === 0;
	if (withinLimits) return undefined;
	const previous = measureText(before);
	if (next.longestRun > MAX_TEXT_RUN_LENGTH && next.longestRun > previous.longestRun) {
		return 'text';
	}
	if (next.mostInlines > MAX_INLINE_ELEMENTS && next.mostInlines > previous.mostInlines) {
		return 'inline';
	}
	if (next.longFormulas > previous.longFormulas) return 'inlineFormula';
	if (next.items > itemBudget && next.items > previous.items) return 'items';
	return undefined;
}
