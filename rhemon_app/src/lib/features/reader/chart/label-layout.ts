// SPDX-License-Identifier: AGPL-3.0-only

export interface LabelTier {
	step: number;
	upright: boolean;
	reach: number;
}

export interface CategoryLabelPlan {
	tiers: readonly LabelTier[];
	firstTiers: readonly (number | undefined)[];
}

export const WIDTH_TIERS: readonly number[] = [0, 20, 28, 34, 40, 56, 76];

const NARROWEST_WIDTH = 16;
const CHARACTER_WIDTH = 0.54;
const WIDE_CHARACTER_WIDTH = 1.05;
const FIRST_WIDE_CHARACTER = 0x1100;
const LINES_PER_LABEL = 2;
const MAX_LABEL_WIDTH = 8;
const LABEL_GAP = 0.5;
const SHORT_LABEL_WIDTH = 3;
const UPRIGHT_LABEL_WIDTH = 1.5;
const WRAPPED_UPRIGHT_LABEL_WIDTH = 2.6;
const HORIZONTAL_REACH = 12;
const UPRIGHT_REACH = 9;
const WRAPPED_UPRIGHT_REACH = 6;
const WORD_TOLERANCE = 1.1;

export function estimateTextWidth(text: string): number {
	let width = 0;
	for (const character of text) {
		const wide = (character.codePointAt(0) ?? 0) >= FIRST_WIDE_CHARACTER;
		width += wide ? WIDE_CHARACTER_WIDTH : CHARACTER_WIDTH;
	}
	return width;
}

export function estimateLongestWidth(texts: readonly string[]): number {
	return texts.reduce((longest, text) => Math.max(longest, estimateTextWidth(text)), 0);
}

function estimateLabelWidth(label: string): number {
	const longestWord = estimateLongestWidth(label.split(/[\s-]+/));
	return Math.min(
		Math.max(longestWord, estimateTextWidth(label) / LINES_PER_LABEL),
		MAX_LABEL_WIDTH
	);
}

function plotWidth(tier: number, reserved: number): number {
	return Math.max(Math.max(WIDTH_TIERS[tier], NARROWEST_WIDTH) - reserved, 1);
}

export function findLabelStep(ratio: number): number {
	return 2 ** Math.max(Math.ceil(Math.log2(ratio)), 0);
}

export function planCategoryLabels(labels: readonly string[], reserved: number): CategoryLabelPlan {
	const needed = labels.reduce((longest, label) => Math.max(longest, estimateLabelWidth(label)), 0);
	const tiers = WIDTH_TIERS.map((_, tier): LabelTier => {
		const width = plotWidth(tier, reserved);
		const ratio = ((needed + LABEL_GAP) * labels.length) / width;
		const wordy = needed > SHORT_LABEL_WIDTH;
		if (wordy && ratio > WORD_TOLERANCE && labels.length * UPRIGHT_LABEL_WIDTH <= width) {
			const wraps = labels.length * WRAPPED_UPRIGHT_LABEL_WIDTH <= width;
			return { step: 1, upright: true, reach: wraps ? WRAPPED_UPRIGHT_REACH : UPRIGHT_REACH };
		}
		const step = wordy && ratio <= WORD_TOLERANCE ? 1 : findLabelStep(ratio);
		return { step, upright: false, reach: HORIZONTAL_REACH };
	});
	const firstTiers = labels.map((_, index) => {
		const tier = tiers.findIndex(({ step }) => index % step === 0);
		return tier === -1 ? undefined : tier;
	});
	return { tiers, firstTiers };
}

export function findFittingTier(
	texts: readonly string[],
	slots: number,
	reserved: number
): number | undefined {
	const needed = estimateLongestWidth(texts) + LABEL_GAP;
	const tier = WIDTH_TIERS.findIndex((_, index) => plotWidth(index, reserved) / slots >= needed);
	return tier === -1 ? undefined : tier;
}

export function spreadLabels(positions: readonly number[], gap: number): number[] {
	const order = positions.map((_, index) => index).sort((a, b) => positions[a] - positions[b]);
	const spread = [...positions];
	const spacing = Math.min(gap, 100 / Math.max(positions.length - 1, 1));
	let previous = -Infinity;
	for (const index of order) {
		previous = Math.max(positions[index], previous + spacing);
		spread[index] = previous;
	}
	let next = 100 + spacing;
	for (const index of order.toReversed()) {
		next = Math.min(spread[index], next - spacing);
		spread[index] = next;
	}
	return spread;
}
