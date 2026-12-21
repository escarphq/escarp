// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';

export const REDACTION_CATEGORIES = [
	'copyright',
	'privacy',
	'personality_rights',
	'illegal',
	'other'
] as const;

export type RedactionCategory = (typeof REDACTION_CATEGORIES)[number];

const CATEGORY_LABELS: Record<RedactionCategory, () => string> = {
	copyright: m.console_redaction_category_copyright,
	privacy: m.console_redaction_category_privacy,
	personality_rights: m.console_redaction_category_personality_rights,
	illegal: m.console_redaction_category_illegal,
	other: m.console_redaction_category_other
};

function isRedactionCategory(value: string): value is RedactionCategory {
	return Object.hasOwn(CATEGORY_LABELS, value);
}

export function describeRedactionCategory(category: string): string {
	return isRedactionCategory(category) ? CATEGORY_LABELS[category]() : category;
}
