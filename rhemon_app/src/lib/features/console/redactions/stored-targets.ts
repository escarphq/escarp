// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';
import type { StoredRedaction } from './api.ts';

const EVERYTHING = 'all';

type Targets = StoredRedaction['targets'];
type DescribeCount = (parameters: { count: number }) => string;

const LIST_TARGETS: readonly (readonly [string, DescribeCount])[] = [
	['summaries', m.console_redaction_target_summaries],
	['addresses', m.console_redaction_target_addresses],
	['address_change_reasons', m.console_redaction_target_reasons],
	['media', m.console_redaction_target_media]
];

const FLAG_TARGETS: readonly (readonly [string, () => string])[] = [
	['display_name', m.console_redaction_profile_display_name],
	['biography', m.console_redaction_profile_biography],
	['withdraw_document', m.console_redaction_profile_withdraw]
];

function describeElements(targets: Targets, isArticle: boolean): string[] {
	const { elements, revisions } = targets;
	if (elements === EVERYTHING) {
		if (!isArticle) return [m.console_redaction_profile_mode_everything()];
		return [
			revisions === EVERYTHING
				? m.console_redaction_target_all_versions()
				: m.console_redaction_target_versions({ count: countItems(revisions) })
		];
	}
	const count = countItems(elements);
	return count > 0 ? [m.console_redaction_target_elements({ count })] : [];
}

function countItems(value: unknown): number {
	return Array.isArray(value) ? value.length : 0;
}

export function listStoredTargets({ targets, subject }: StoredRedaction): string[] {
	const lists = LIST_TARGETS.flatMap(([key, describe]) => {
		const count = countItems(targets[key]);
		return count > 0 ? [describe({ count })] : [];
	});
	const flags = FLAG_TARGETS.flatMap(([key, describe]) =>
		targets[key] === true ? [describe()] : []
	);
	return [...describeElements(targets, subject.type === 'article'), ...lists, ...flags];
}
