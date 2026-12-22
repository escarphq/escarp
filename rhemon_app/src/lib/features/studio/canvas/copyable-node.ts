// SPDX-License-Identifier: AGPL-3.0-only

import {
	CONNECTOR_MARKERS,
	MAX_CONNECTOR_WIDTH,
	resolveConnector
} from '#lib/features/documents/connectors.ts';
import { CONNECTOR_SIDES } from '#lib/features/documents/connector-geometry.ts';
import { MIN_CROP_SIZE } from '#lib/features/documents/image-crop.ts';
import { AUTO_LAYOUT_SPACING_MAX } from '#lib/features/documents/layout.ts';
import {
	MAX_COLUMN_GRID_COUNT,
	MAX_FORMULA_LENGTH,
	MAX_FRAME_POSITION,
	MAX_FRAME_ROTATION,
	MAX_FRAME_SIZE,
	MAX_FRAME_Z,
	MAX_NODE_NAME_LENGTH,
	MIN_COLUMN_GRID_COUNT,
	MIN_FRAME_Z
} from '#lib/features/documents/limits.ts';
import {
	MAX_PATH_POINTS,
	MAX_STROKE_WIDTH,
	MIN_PATH_POINTS
} from '#lib/features/documents/paths.ts';
import { isValidName } from '#lib/features/documents/plain-text.ts';
import { isShapeKind } from '#lib/features/documents/shapes.ts';
import type {
	ArticleDocument,
	DocumentNode,
	FigureNode,
	ImageCrop
} from '#lib/features/documents/types.ts';
import { CHART_FIELDS, isConsistentChart, OPTIONAL_CHART_FIELDS } from './copyable-chart.ts';
import {
	areCopyableBlocks,
	areCopyableEntries,
	isAlternativeText,
	isCopyableContent
} from './copyable-content.ts';
import { hasCopyableStyle } from './copyable-style.ts';
import { isConsistentTable, OPTIONAL_TABLE_FIELDS, TABLE_FIELDS } from './copyable-table.ts';
import { MAX_GROUP_HEIGHT, MAX_GROUP_WIDTH } from './grouping.ts';
import {
	createChoiceRule,
	createIntegerRule,
	createListRule,
	createNumberRule,
	createPositiveRule,
	createRecordRule,
	createTextRule,
	createVariantRule,
	isColor,
	isElementId,
	isFlag,
	isRecord,
	isText,
	type FieldRules,
	type Rule
} from './value-rules.ts';

const CROP_TOLERANCE = 1e-6;
const FORBIDDEN_FORMULA_CHARACTER = /[^\P{Cc}\n]/u;

const isPosition = createNumberRule({ min: -MAX_FRAME_POSITION, max: MAX_FRAME_POSITION });
const isSize = createPositiveRule(MAX_FRAME_SIZE);
const isLayer = createIntegerRule(MIN_FRAME_Z, MAX_FRAME_Z);
const isSpacing = createIntegerRule(0, AUTO_LAYOUT_SPACING_MAX);
const isShare = createNumberRule({ min: 0, max: 1 });
const isCropSize = createNumberRule({ min: MIN_CROP_SIZE, max: 1 });
const isMarker = createChoiceRule(...CONNECTOR_MARKERS);
const isLayerName: Rule = (value) =>
	typeof value === 'string' && isValidName(value, MAX_NODE_NAME_LENGTH);

export const isCopyableFrame: Rule = createRecordRule(
	{ x: isPosition, y: isPosition, width: isSize, height: isSize, z: isLayer },
	{ rotation: createNumberRule({ min: -MAX_FRAME_ROTATION, max: MAX_FRAME_ROTATION }) }
);

function createBreakpointRule(rule: Rule): Rule {
	return createRecordRule({}, { compact: rule, medium: rule, wide: rule });
}

const isColumnGrid = createRecordRule(
	{ count: createIntegerRule(MIN_COLUMN_GRID_COUNT, MAX_COLUMN_GRID_COUNT) },
	{ gutter: isSpacing, margin: isSpacing }
);

const isGroupLayout = createVariantRule(
	{
		free: createRecordRule(
			{
				mode: isText,
				width: createIntegerRule(1, MAX_GROUP_WIDTH),
				height: createIntegerRule(1, MAX_GROUP_HEIGHT)
			},
			{ columnGrid: isColumnGrid }
		),
		auto: createRecordRule({
			mode: isText,
			direction: createChoiceRule('row', 'column'),
			gap: isSpacing,
			padding: isSpacing,
			align: createChoiceRule('start', 'center', 'end', 'stretch')
		})
	},
	'mode'
);

const isPathHandle = createRecordRule({ x: isPosition, y: isPosition });

const isConnectorEnd = createRecordRule(
	{ node: isElementId },
	{ side: createChoiceRule(...CONNECTOR_SIDES) }
);

const LAYER: FieldRules = { name: isLayerName, locked: isFlag };

const PLACED: FieldRules = {
	...LAYER,
	frames: createBreakpointRule(isCopyableFrame),
	style: isRecord,
	stylePreset: isElementId
};

function createNodeRule(required: FieldRules, optional: FieldRules = PLACED): Rule {
	return createRecordRule({ type: isText, ...required }, optional);
}

const NODE_RULES: Readonly<Record<string, Rule>> = {
	heading: createNodeRule({ content: isCopyableContent }),
	text: createNodeRule({ blocks: areCopyableBlocks }),
	facts: createNodeRule({ entries: areCopyableEntries }),
	figure: createNodeRule(
		{ media: isElementId },
		{
			...PLACED,
			alt: isAlternativeText,
			decorative: isFlag,
			caption: isCopyableContent,
			crop: createRecordRule({ x: isShare, y: isShare, width: isCropSize, height: isCropSize }),
			fit: createChoiceRule('contain')
		}
	),
	table: createNodeRule(TABLE_FIELDS, {
		...PLACED,
		...OPTIONAL_TABLE_FIELDS,
		caption: isCopyableContent
	}),
	chart: createNodeRule(CHART_FIELDS, {
		...PLACED,
		...OPTIONAL_CHART_FIELDS,
		caption: isCopyableContent
	}),
	formula: createNodeRule(
		{
			tex: createTextRule(MAX_FORMULA_LENGTH, (tex) => !FORBIDDEN_FORMULA_CHARACTER.test(tex))
		},
		{ ...PLACED, alt: isAlternativeText, caption: isCopyableContent }
	),
	shape: createNodeRule({ shape: isShapeKind, fill: isColor }),
	path: createNodeRule(
		{
			width: isSize,
			height: isSize,
			points: createListRule(
				createRecordRule({ x: isPosition, y: isPosition }, { in: isPathHandle, out: isPathHandle }),
				MIN_PATH_POINTS,
				MAX_PATH_POINTS
			)
		},
		{
			...PLACED,
			closed: isFlag,
			fill: isColor,
			stroke: createRecordRule({ color: isColor, width: createPositiveRule(MAX_STROKE_WIDTH) }),
			alt: isAlternativeText
		}
	),
	group: createNodeRule(
		{ children: createListRule(isElementId) },
		{ ...PLACED, layouts: createBreakpointRule(isGroupLayout) }
	),
	connector: createNodeRule(
		{
			from: isConnectorEnd,
			to: isConnectorEnd,
			stroke: createRecordRule(
				{ color: isColor, width: createPositiveRule(MAX_CONNECTOR_WIDTH) },
				{ line: createChoiceRule('dashed', 'dotted') }
			)
		},
		{
			...LAYER,
			route: createChoiceRule('elbow', 'curve'),
			start: isMarker,
			end: isMarker,
			z: isLayer,
			alt: isAlternativeText
		}
	)
};

function isInsideImage({ x, y, width, height }: ImageCrop): boolean {
	const edge = 1 + CROP_TOLERANCE;
	return x + width <= edge && y + height <= edge;
}

function isConsistent(node: DocumentNode): boolean {
	switch (node.type) {
		case 'figure': {
			const { decorative, alt, crop } = node as FigureNode;
			return (decorative !== true || !alt) && (crop === undefined || isInsideImage(crop));
		}
		case 'table':
			return isConsistentTable(node);
		case 'chart':
			return isConsistentChart(node);
		case 'path':
			return node.closed === true || node.fill === undefined;
		case 'connector':
			return resolveConnector(node) !== undefined;
		default:
			return true;
	}
}

const isKnownNode = createVariantRule(NODE_RULES);

export function withoutLock(node: DocumentNode): DocumentNode {
	if (node.locked === undefined) return node;
	const copy = { ...node };
	delete copy.locked;
	return copy;
}

function hasStylePreset(document: ArticleDocument, id: unknown): boolean {
	const root = document.nodes[document.root];
	const presets: unknown =
		root.type === 'article' || root.type === 'profile' ? root.stylePresets : [];
	return Array.isArray(presets) && presets.some((preset) => isRecord(preset) && preset.id === id);
}

export function withStylePresetOf(document: ArticleDocument, node: DocumentNode): DocumentNode {
	if (node.stylePreset === undefined || hasStylePreset(document, node.stylePreset)) return node;
	const copy = { ...node };
	delete copy.stylePreset;
	return copy;
}

export function isCopyableNode(value: unknown): value is DocumentNode {
	if (!isKnownNode(value)) return false;
	const node = value as DocumentNode;
	return hasCopyableStyle(node) && isConsistent(node);
}
