// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';
import type { RedactionCounts, RedactionResult } from './api.ts';

type Describe = (parameters: { count: number }) => string;

function describeCounts(entries: readonly (readonly [number, Describe])[]): string[] {
	return entries.flatMap(([count, describe]) => (count > 0 ? [describe({ count })] : []));
}

export function listCountEffects(affected: RedactionCounts): string[] {
	return describeCounts([
		[affected.redactedRevisions, m.console_redaction_count_versions],
		[affected.remappedRevisions, m.console_redaction_count_remapped],
		[affected.drafts, m.console_redaction_count_drafts],
		[affected.addresses, m.console_redaction_count_addresses],
		[affected.addressChangeReasons, m.console_redaction_count_reasons]
	]);
}

export function listResultEffects(result: RedactionResult): string[] {
	if (result.kind === 'article') {
		return [
			...listCountEffects(result.affected),
			...describeCounts([[result.removedMediaIds.length, m.console_redaction_count_media]])
		];
	}
	const { affected } = result;
	return [
		...(affected.documentRedacted ? [m.console_redaction_done_profile_document()] : []),
		...(affected.documentWithdrawn ? [m.console_redaction_done_profile_withdrawn()] : []),
		...(affected.displayNameReset ? [m.console_redaction_done_profile_name()] : []),
		...(affected.biographyReset ? [m.console_redaction_done_profile_biography()] : []),
		...describeCounts([[affected.drafts, m.console_redaction_count_drafts]])
	];
}
