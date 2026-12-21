// SPDX-License-Identifier: AGPL-3.0-only

import { canStackChart, hasChartAxes } from '#lib/features/documents/charts.ts';
import { setNodeField, type Transaction } from '#lib/features/documents/operations.ts';
import type {
	ArticleDocument,
	ChartKind,
	DocumentNode,
	NodeId
} from '#lib/features/documents/types.ts';
import { m } from '#lib/paraglide/messages.js';
import type { ChartData } from './chart-data.ts';

export interface ChartStore {
	readonly document: ArticleDocument;
	commit: (transaction: Transaction) => boolean;
	undo?: () => void;
	redo?: () => void;
}

export interface ChartPreviewStore extends ChartStore {
	preview: (transaction: Transaction) => boolean;
	cancelPreview: () => void;
}

export interface ChartTarget {
	id: NodeId;
	node: DocumentNode;
}

export type ChartFields = Readonly<Record<string, unknown>>;

type ChartAxis = 'xAxis' | 'yAxis';

const KIND_RULES: readonly { field: string; allowed: (kind: ChartKind) => boolean }[] = [
	{ field: 'horizontal', allowed: (kind) => kind === 'bar' },
	{ field: 'stacked', allowed: canStackChart },
	{ field: 'xAxis', allowed: hasChartAxes },
	{ field: 'yAxis', allowed: hasChartAxes }
];

const removedFields = new WeakMap<ChartStore, Map<NodeId, ChartFields>>();

function isRecord(value: unknown): value is Record<string, unknown> {
	return typeof value === 'object' && value !== null && !Array.isArray(value);
}

function isSame(a: unknown, b: unknown): boolean {
	return a === b || JSON.stringify(a) === JSON.stringify(b);
}

export function changeChart(target: ChartTarget, label: string, fields: ChartFields): Transaction {
	const operations = Object.entries(fields)
		.filter(([field, value]) => !isSame(target.node[field], value))
		.map(([field, value]) => setNodeField(target.id, field, value));
	return { label, operations };
}

export function changeChartData(target: ChartTarget, label: string, data: ChartData): Transaction {
	return changeChart(target, label, { categories: data.categories, series: data.series });
}

export function mergeAxis(node: DocumentNode, axis: ChartAxis, changes: ChartFields): unknown {
	const existing = node[axis];
	const merged = { ...(isRecord(existing) ? existing : {}), ...changes };
	const kept = Object.entries(merged).filter(([, value]) => value !== undefined);
	return kept.length === 0 ? undefined : Object.fromEntries(kept);
}

export function setSeriesColor(
	target: ChartTarget,
	data: ChartData,
	column: number,
	color: string | undefined
): Transaction {
	const changed = { ...data.series[column], color };
	if (color === undefined) delete changed.color;
	return changeChart(target, m.studio_history_chart_color(), {
		series: data.series.with(column, changed)
	});
}

function pickKindFields(node: DocumentNode): ChartFields {
	return Object.fromEntries(
		KIND_RULES.flatMap(({ field }) => (node[field] === undefined ? [] : [[field, node[field]]]))
	);
}

export function switchChartKind(store: ChartStore, { id, node }: ChartTarget, kind: ChartKind) {
	const removed = removedFields.get(store) ?? new Map<NodeId, ChartFields>();
	const known = { ...removed.get(id), ...pickKindFields(node) };
	const fields = KIND_RULES.map(({ field, allowed }) => ({
		field,
		value: known[field],
		kept: allowed(kind)
	}));
	const changes: ChartFields = Object.fromEntries(
		fields.map(({ field, value, kept }) => [field, kept ? value : undefined])
	);
	const committed = store.commit(
		changeChart({ id, node }, m.studio_history_chart_kind(), { chart: kind, ...changes })
	);
	if (!committed) return;
	const parked = fields.filter(({ value, kept }) => !kept && value !== undefined);
	removed.set(id, Object.fromEntries(parked.map(({ field, value }) => [field, value])));
	removedFields.set(store, removed);
}
