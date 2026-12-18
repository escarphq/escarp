// SPDX-License-Identifier: AGPL-3.0-only

import type { NodeId } from '#lib/features/documents/types.ts';
import type { Diagnostic } from '../checks/diagnostics.ts';

export function listSelectionIssues(
	diagnostics: readonly Diagnostic[],
	ids: readonly NodeId[]
): Diagnostic[] {
	const selected = new Set(ids);
	return diagnostics.filter(
		(diagnostic) => diagnostic.nodeId !== undefined && selected.has(diagnostic.nodeId)
	);
}
