// SPDX-License-Identifier: AGPL-3.0-only

import { listChartNumbers, type ResolvedChart } from '#lib/features/documents/charts.ts';
import {
	estimateLongestWidth,
	estimateTextWidth,
	findFittingTier,
	planCategoryLabels,
	spreadLabels,
	type LabelTier
} from './label-layout.ts';
import {
	formatAreaPath,
	formatLinePath,
	layoutBars,
	listIsolatedPoints,
	locateCategory,
	locatePoints,
	locateValue,
	type Bar,
	type PlotPoint
} from './marks.ts';
import { createTickFormatter, type NumberFormatter } from './numbers.ts';
import { layoutExtents, type Extents } from './stacking.ts';
import { placePointLabels } from './value-labels.ts';
import { createValueScale, type ValueScale } from './value-scale.ts';

export type LabelAnchor = 'start' | 'middle' | 'end';

export interface ValueLabel {
	x: number;
	y: number;
	shiftX: number;
	shiftY: number;
	anchor: LabelAnchor;
	text: string;
	tier: number;
}

export interface SeriesShape {
	index: number;
	line: string;
	area: string | undefined;
	markers: readonly PlotPoint[];
}

export interface PlotTick {
	value: number;
	position: number;
	label: string;
	tier: number;
}

export interface CategoryLabel {
	index: number;
	position: number;
	text: string;
	tier: number;
}

export interface EndLabel {
	index: number;
	position: number;
}

export interface CartesianLayout {
	scale: ValueScale;
	clipped: boolean;
	ticks: readonly PlotTick[];
	baseline: number | undefined;
	categoryLabels: readonly CategoryLabel[];
	labelTiers: readonly LabelTier[];
	rowsHeight: number;
	bars: readonly Bar[];
	shapes: readonly SeriesShape[];
	valueLabels: readonly ValueLabel[];
	endMargin: number;
	endLabels: readonly EndLabel[];
}

const FULL = 100;
const AXIS_GAP = 0.8;
const MAX_ROW_LABEL_WIDTH = 10;
const MAX_END_LABEL_WIDTH = 8;
const MAX_ROW_LABELS = 60;
const ROW_HEIGHT = 1.6;
const LANE_HEIGHT = 1;
const LANE_MARGIN = 0.8;
const MAX_MARKED_CATEGORIES = 30;
const SPARSE_MARKERS = 8;
const END_LABEL_GAP = 9;
const MIN_LABELED_LENGTH = 8;
const TIP_GAP = 0.4;
const CENTERED_BASELINE = 0.35;
const HANGING_BASELINE = 1.05;

function isInside({ y }: PlotPoint): boolean {
	return y >= 0 && y <= FULL;
}

function selectMarkers(
	points: readonly (PlotPoint | null)[],
	index: number,
	seriesCount: number,
	marked: boolean
): PlotPoint[] {
	const isolated = listIsolatedPoints(points);
	const step = Math.ceil(points.length / SPARSE_MARKERS);
	const offset = Math.floor((step * index) / seriesCount);
	return points.flatMap((point, category) => {
		if (point === null || !isInside(point)) return [];
		if (isolated.has(category)) return [point];
		if (!marked) return [];
		if (points.length <= MAX_MARKED_CATEGORIES) return [point];
		return seriesCount > 1 && category % step === offset ? [point] : [];
	});
}

function buildShapes(chart: ResolvedChart, extents: Extents, scale: ValueScale): SeriesShape[] {
	return extents.map((row, index) => {
		const upper = locatePoints(row, scale, 'end');
		return {
			index,
			line: formatLinePath(upper),
			area:
				chart.kind === 'area'
					? formatAreaPath(upper, locatePoints(row, scale, 'start'))
					: undefined,
			markers: selectMarkers(upper, index, extents.length, chart.kind === 'line')
		};
	});
}

function labelBar(
	bar: Bar,
	text: string,
	stacked: boolean,
	tiers: { tip: number | undefined; reserved: number }
): ValueLabel[] {
	const horizontal = bar.direction === 'left' || bar.direction === 'right';
	const middleX = bar.x + bar.width / 2;
	const middleY = bar.y + bar.height / 2;
	if (stacked) {
		const length = horizontal ? bar.width : bar.height;
		if (length < MIN_LABELED_LENGTH) return [];
		const tier = horizontal ? findFittingTier([text], FULL / length, tiers.reserved) : tiers.tip;
		if (tier === undefined) return [];
		return [
			{
				x: middleX,
				y: middleY,
				shiftX: 0,
				shiftY: CENTERED_BASELINE,
				anchor: 'middle',
				text,
				tier
			}
		];
	}
	if (tiers.tip === undefined) return [];
	const place = {
		up: { x: middleX, y: bar.y, shiftX: 0, shiftY: -TIP_GAP, anchor: 'middle' },
		down: {
			x: middleX,
			y: bar.y + bar.height,
			shiftX: 0,
			shiftY: HANGING_BASELINE,
			anchor: 'middle'
		},
		right: {
			x: bar.x + bar.width,
			y: middleY,
			shiftX: TIP_GAP,
			shiftY: CENTERED_BASELINE,
			anchor: 'start'
		},
		left: { x: bar.x, y: middleY, shiftX: -TIP_GAP, shiftY: CENTERED_BASELINE, anchor: 'end' }
	} as const;
	return [{ ...place[bar.direction], text, tier: tiers.tip }];
}

function buildValueLabels(
	chart: ResolvedChart,
	layout: { bars: readonly Bar[]; extents: Extents; scale: ValueScale; reserved: number },
	formatValue: NumberFormatter
): ValueLabel[] {
	if (!chart.showValues) return [];
	const texts = listChartNumbers(chart.series).map(formatValue);
	const count = chart.categories.length;
	const read = (series: number, category: number) =>
		formatValue(chart.series[series].values[category] ?? 0);
	if (chart.kind === 'bar') {
		const lanes = chart.stacked ? 1 : chart.series.length;
		const tip = chart.horizontal ? 0 : findFittingTier(texts, count * lanes, layout.reserved);
		return layout.bars.flatMap((bar) =>
			labelBar(bar, read(bar.series, bar.category), chart.stacked, {
				tip,
				reserved: layout.reserved
			})
		);
	}
	const tier = findFittingTier(texts, count, layout.reserved);
	if (tier === undefined) return [];
	const rows = layout.extents.map((row) => locatePoints(row, layout.scale, 'end'));
	return placePointLabels(rows)
		.filter(isInside)
		.map(({ series, category, x, y, side }) => ({
			x,
			y,
			shiftX: 0,
			shiftY: side === 'above' ? -TIP_GAP * 1.5 : HANGING_BASELINE + TIP_GAP,
			anchor: 'middle',
			text: read(series, category),
			tier
		}));
}

function placeEndLabels(chart: ResolvedChart, extents: Extents, scale: ValueScale): EndLabel[] {
	const direct = chart.kind !== 'bar' && chart.legend === 'none' && chart.series.length > 1;
	if (!direct) return [];
	const ends = extents.flatMap((row, index) => {
		const last = row.findLast((extent) => extent !== null);
		if (!last) return [];
		const value = chart.stacked ? (last.start + last.end) / 2 : last.end;
		return [{ index, position: Math.min(Math.max(locateValue(scale, value), 0), FULL) }];
	});
	const positions = spreadLabels(
		ends.map(({ position }) => position),
		END_LABEL_GAP
	);
	return ends.map(({ index }, order) => ({ index, position: positions[order] }));
}

function buildTicks(
	scale: ValueScale,
	horizontal: boolean,
	reserved: number,
	locale: string
): PlotTick[] {
	const format = createTickFormatter(scale.ticks, locale);
	const labels = scale.ticks.map(format);
	const { firstTiers } = planCategoryLabels(labels, reserved);
	return scale.ticks.map((value, index) => ({
		value,
		position: horizontal ? FULL - locateValue(scale, value) : locateValue(scale, value),
		label: labels[index],
		tier: horizontal ? (firstTiers[index] ?? Infinity) : 0
	}));
}

function measureRows(chart: ResolvedChart, step: number): number {
	const lanes = chart.stacked ? 1 : chart.series.length;
	const row = Math.max(lanes * LANE_HEIGHT + LANE_MARGIN, ROW_HEIGHT);
	return (chart.categories.length / step) * row;
}

function measureEndMargin(ticks: readonly PlotTick[], labels: readonly ValueLabel[]): number {
	const lastTick = estimateTextWidth(ticks.at(-1)?.label ?? '') / 2;
	const outside = estimateLongestWidth(labels.map(({ text }) => text));
	return Math.max(lastTick, outside === 0 ? 0 : outside + TIP_GAP);
}

export function layoutCartesianChart(
	chart: ResolvedChart,
	formatValue: NumberFormatter,
	locale: string
): CartesianLayout {
	const { categories, horizontal, stacked } = chart;
	const extents = layoutExtents(chart.series, stacked);
	const values = extents.flatMap((row) => row.flatMap((extent) => (extent ? [extent.end] : [])));
	const scale = createValueScale(values, {
		includeZero: chart.kind !== 'line',
		min: chart.min,
		max: chart.max
	});
	const endLabels = placeEndLabels(chart, extents, scale);
	const endWidth =
		endLabels.length === 0
			? 0
			: Math.min(estimateLongestWidth(chart.series.map(({ name }) => name)), MAX_END_LABEL_WIDTH);
	const rowLabelWidth = Math.min(estimateLongestWidth(categories), MAX_ROW_LABEL_WIDTH);
	const ticks = buildTicks(scale, horizontal, rowLabelWidth + AXIS_GAP, locale);
	const reserved = horizontal
		? rowLabelWidth + AXIS_GAP
		: estimateLongestWidth(ticks.map(({ label }) => label)) + AXIS_GAP + endWidth;
	const rowStep = Math.ceil(categories.length / MAX_ROW_LABELS);
	const plan = horizontal
		? { tiers: [], firstTiers: categories.map((_, index) => (index % rowStep ? undefined : 0)) }
		: planCategoryLabels(categories, reserved);
	const bars = chart.kind === 'bar' ? layoutBars(extents, scale, { horizontal, stacked }) : [];
	const valueLabels = buildValueLabels(chart, { bars, extents, scale, reserved }, formatValue);
	return {
		scale,
		clipped: chart.min !== undefined || chart.max !== undefined,
		ticks,
		baseline: ticks.find(({ value }) => value === 0)?.position,
		categoryLabels: categories.flatMap((text, index) => {
			const tier = plan.firstTiers[index];
			if (tier === undefined || text === '') return [];
			return [{ index, position: locateCategory(index, categories.length), text, tier }];
		}),
		labelTiers: plan.tiers,
		rowsHeight: horizontal ? measureRows(chart, rowStep) : 0,
		bars,
		shapes: chart.kind === 'bar' ? [] : buildShapes(chart, extents, scale),
		valueLabels,
		endMargin: horizontal ? measureEndMargin(ticks, stacked ? [] : valueLabels) : 0,
		endLabels
	};
}
