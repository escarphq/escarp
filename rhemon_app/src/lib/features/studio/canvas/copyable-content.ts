// SPDX-License-Identifier: AGPL-3.0-only

import {
	MAX_ALT_LENGTH,
	MAX_LOCATOR_LENGTH,
	MAX_MARKS_PER_RUN,
	MAX_TEXT_RUN_LENGTH
} from '#lib/features/documents/limits.ts';
import { isMathInline } from '#lib/features/documents/formulas.ts';
import { isAcceptedLinkHref } from '../text/commands.ts';
import {
	createLineRule,
	createListRule,
	createRecordRule,
	createVariantRule,
	isElementId,
	isFlag,
	isText,
	type Rule
} from './value-rules.ts';

const isLocator = createLineRule(MAX_LOCATOR_LENGTH);
const isLine = createLineRule(MAX_TEXT_RUN_LENGTH);
const isDescription = createLineRule(MAX_ALT_LENGTH);

const isPlainMark = createRecordRule({ type: isText });

const isMark = createVariantRule({
	strong: isPlainMark,
	emphasis: isPlainMark,
	code: isPlainMark,
	subscript: isPlainMark,
	superscript: isPlainMark,
	link: createRecordRule({
		type: isText,
		href: (href) => typeof href === 'string' && isAcceptedLinkHref(href)
	})
});

const isMarkList = createListRule(isMark, 0, MAX_MARKS_PER_RUN);

function hasDistinctMarks(marks: unknown): boolean {
	const types = (marks as { type: string }[]).map(({ type }) => type);
	return new Set(types).size === types.length;
}

const isSourceList = createListRule(isElementId, 1);

const isInline = createVariantRule({
	text: createRecordRule(
		{ type: isText, text: (text) => text !== '' && isLine(text) },
		{ marks: (marks) => isMarkList(marks) && hasDistinctMarks(marks) }
	),
	citation: createRecordRule(
		{
			type: isText,
			id: isElementId,
			sources: (sources) =>
				isSourceList(sources) && new Set(sources as string[]).size === (sources as string[]).length
		},
		{ locator: (locator) => isLocator(locator) && !isBlank(locator) }
	),
	math: (inline) =>
		createRecordRule({ type: isText, tex: isText }, { alt: isAlternativeText })(inline) &&
		isMathInline(inline as object)
});

function isBlank(text: unknown): boolean {
	return (text as string).trim() === '';
}

export function isAlternativeText(alt: unknown): boolean {
	return isDescription(alt) && (alt === '' || !isBlank(alt));
}

export const isCopyableContent: Rule = createListRule(isInline);

const isListItem = createRecordRule({ id: isElementId, content: isCopyableContent });

const isBlock = createVariantRule({
	paragraph: createRecordRule({ type: isText, id: isElementId, content: isCopyableContent }),
	quote: createRecordRule(
		{ type: isText, id: isElementId, content: isCopyableContent },
		{ attribution: isCopyableContent }
	),
	list: createRecordRule({
		type: isText,
		id: isElementId,
		ordered: isFlag,
		items: createListRule(isListItem, 1)
	})
});

export const areCopyableBlocks: Rule = createListRule(isBlock, 1);

export const areCopyableEntries: Rule = createListRule(
	createRecordRule({ id: isElementId, label: isCopyableContent, value: isCopyableContent })
);
