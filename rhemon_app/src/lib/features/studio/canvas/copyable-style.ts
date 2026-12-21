// SPDX-License-Identifier: AGPL-3.0-only

import { MAX_GRADIENT_STOPS, MAX_SHADOWS } from '#lib/features/documents/limits.ts';
import {
	acceptsBackgroundColor,
	acceptsStyleGroup,
	MIN_GRADIENT_STOPS,
	resolveGradient,
	STYLE_LIMITS
} from '#lib/features/documents/node-style.ts';
import type { DocumentNode } from '#lib/features/documents/types.ts';
import {
	createChoiceRule,
	createListRule,
	createNumberRule,
	createPositiveRule,
	createRecordRule,
	createVariantRule,
	isColor,
	isElementId,
	isRecord,
	isText
} from './value-rules.ts';

const FONT_WEIGHT_STEP = 100;

const isShare = createNumberRule({ min: 0, max: 1 });
const isWeight = createNumberRule(STYLE_LIMITS.fontWeight);
const isShadowOffset = createNumberRule(STYLE_LIMITS.shadowOffset);

const isStopList = createListRule(
	createRecordRule({ color: isColor, position: isShare }),
	MIN_GRADIENT_STOPS,
	MAX_GRADIENT_STOPS
);

const isGradient = createVariantRule({
	linear: createRecordRule({
		type: isText,
		angle: createNumberRule(STYLE_LIMITS.gradientAngle),
		stops: isStopList
	}),
	radial: createRecordRule({
		type: isText,
		x: isShare,
		y: isShare,
		radius: createPositiveRule(STYLE_LIMITS.gradientRadius.max),
		stops: isStopList
	})
});

const isStyle = createRecordRule(
	{},
	{
		typography: createRecordRule(
			{},
			{
				font: createChoiceRule('sans', 'reading', 'serif', 'mono'),
				size: createNumberRule(STYLE_LIMITS.fontSize),
				weight: (weight) => isWeight(weight) && (weight as number) % FONT_WEIGHT_STEP === 0,
				lineHeight: createNumberRule(STYLE_LIMITS.lineHeight),
				letterSpacing: createNumberRule(STYLE_LIMITS.letterSpacing),
				align: createChoiceRule('start', 'center', 'end', 'justify'),
				paragraphSpacing: createNumberRule(STYLE_LIMITS.paragraphSpacing),
				color: isColor
			}
		),
		background: createRecordRule(
			{},
			{
				color: isColor,
				gradient: (gradient) => isGradient(gradient) && resolveGradient(gradient) !== undefined,
				image: createRecordRule(
					{ media: isElementId, fit: createChoiceRule('cover', 'contain', 'tile') },
					{
						x: isShare,
						y: isShare,
						scale: createNumberRule(STYLE_LIMITS.imageScale),
						opacity: isShare
					}
				)
			}
		),
		border: createRecordRule(
			{ color: isColor, width: createPositiveRule(STYLE_LIMITS.borderWidth.max) },
			{ line: createChoiceRule('dashed', 'dotted') }
		),
		radius: createNumberRule(STYLE_LIMITS.radius),
		padding: createNumberRule(STYLE_LIMITS.padding),
		shadows: createListRule(
			createRecordRule(
				{
					x: isShadowOffset,
					y: isShadowOffset,
					blur: createNumberRule(STYLE_LIMITS.shadowBlur),
					color: isColor
				},
				{ spread: isShadowOffset }
			),
			0,
			MAX_SHADOWS
		)
	}
);

export function hasCopyableStyle(node: DocumentNode): boolean {
	const { style } = node;
	if (style === undefined) return true;
	if (!isStyle(style) || !isRecord(style)) return false;
	const groups = Object.keys(style).filter((group) => style[group] !== undefined);
	if (!groups.every((group) => acceptsStyleGroup(node, group))) return false;
	const { background } = style;
	return acceptsBackgroundColor(node) || !isRecord(background) || background.color === undefined;
}
