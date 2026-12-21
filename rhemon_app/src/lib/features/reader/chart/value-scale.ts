// SPDX-License-Identifier: AGPL-3.0-only

export interface ValueScale {
	min: number;
	max: number;
	ticks: readonly number[];
	locate: (value: number) => number;
}

export interface ValueScaleOptions {
	includeZero: boolean;
	min?: number;
	max?: number;
}

const TARGET_INTERVALS = 5;
const NICE_FACTORS: readonly number[] = [1, 2, 2.5, 5, 10];
const MAX_DECIMALS = 100;
const STEP_TOLERANCE = 1e-9;
const NEAR_ZERO_SHARE = 0.5;
const FLAT_MARGIN = 0.1;

export function findNiceStep(span: number): number {
	const raw = span / TARGET_INTERVALS;
	const magnitude = 10 ** Math.floor(Math.log10(raw));
	const factor = NICE_FACTORS.find((candidate) => raw / magnitude <= candidate + STEP_TOLERANCE);
	return (factor ?? 10) * magnitude;
}

function roundToStep(value: number, step: number): number {
	const decimals = Math.max(1 - Math.floor(Math.log10(step)), 0);
	return Number(value.toFixed(Math.min(decimals, MAX_DECIMALS))) + 0;
}

function findRange(values: readonly number[], includeZero: boolean): [number, number] {
	const low = Math.min(...values);
	const high = Math.max(...values);
	const startsAtZero = includeZero || low === high || (low > 0 && low < high * NEAR_ZERO_SHARE);
	const endsAtZero = includeZero || low === high || (high < 0 && high > low * NEAR_ZERO_SHARE);
	return [startsAtZero ? Math.min(low, 0) : low, endsAtZero ? Math.max(high, 0) : high];
}

function listTicks(min: number, max: number, step: number): number[] {
	const first = Math.ceil(min / step - STEP_TOLERANCE);
	const last = Math.floor(max / step + STEP_TOLERANCE);
	return Array.from({ length: Math.max(last - first + 1, 0) }, (_, index) =>
		roundToStep((first + index) * step, step)
	);
}

export function createValueScale(
	values: readonly number[],
	options: ValueScaleOptions
): ValueScale {
	const [low, high] = findRange(values.length > 0 ? values : [0], options.includeZero);
	const lower = options.min ?? low;
	const upper = options.max ?? high;
	const margin = Math.max(Math.abs(lower), Math.abs(upper)) * FLAT_MARGIN || 1;
	const start = lower < upper || options.min !== undefined ? lower : upper - margin;
	const end = start < upper ? upper : start + margin;
	const step = findNiceStep(end - start);
	const min = options.min ?? roundToStep(Math.floor(start / step + STEP_TOLERANCE) * step, step);
	const max =
		options.max !== undefined && options.max > min
			? options.max
			: roundToStep(Math.ceil(end / step - STEP_TOLERANCE) * step, step);
	return {
		min,
		max,
		ticks: listTicks(min, max, step),
		locate: (value) => (value - min) / (max - min)
	};
}
