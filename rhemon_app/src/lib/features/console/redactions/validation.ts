// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';
import type { ArticleHistory } from './article-history.ts';
import {
	exceedsArticleLimits,
	hasArticleTargets,
	hasProfileTargets,
	isCaseReference,
	MAX_TARGETS
} from './request.ts';
import type { ArticleSelection, ProfileSelection } from './selection.svelte.ts';

export type SelectionField = 'scope' | 'versions' | 'selection';

export interface SelectionProblem {
	field: SelectionField;
	message: string;
}

export function validateArticleSelection(
	selection: ArticleSelection,
	history: ArticleHistory
): SelectionProblem | null {
	const targets = selection.toTargets(history);
	if (!hasArticleTargets(targets)) {
		return { field: 'selection', message: m.console_redaction_nothing_selected() };
	}
	if (targets.elements !== null) {
		if (selection.scope === null) {
			return { field: 'scope', message: m.console_redaction_scope_missing() };
		}
		if (selection.scope === 'chosen' && selection.versions.size === 0) {
			return { field: 'versions', message: m.console_redaction_versions_missing() };
		}
	}
	return exceedsArticleLimits(targets)
		? { field: 'selection', message: m.console_redaction_problem_too_large() }
		: null;
}

export function validateProfileSelection(selection: ProfileSelection): SelectionProblem | null {
	const targets = selection.toTargets();
	if (!hasProfileTargets(targets)) {
		return { field: 'selection', message: m.console_redaction_nothing_selected() };
	}
	return Array.isArray(targets.elements) && targets.elements.length > MAX_TARGETS
		? { field: 'selection', message: m.console_redaction_problem_too_large() }
		: null;
}

export function describeCaseReferenceError(value: string): string | undefined {
	if (value === '') return m.console_redaction_case_missing();
	return isCaseReference(value) ? undefined : m.console_redaction_case_invalid();
}
