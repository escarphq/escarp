// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';
import type { SelectionKind } from './selection-kind.ts';

export interface PlannedFeature {
	title: string;
	reason: string;
}

const DATA_BINDINGS: PlannedFeature = {
	get title() {
		return m.studio_planned_data_bindings_title();
	},
	get reason() {
		return m.studio_planned_data_bindings_reason();
	}
};

const CONTENT_FEATURES: Readonly<Partial<Record<SelectionKind, readonly PlannedFeature[]>>> = {
	figure: [DATA_BINDINGS],
	facts: [DATA_BINDINGS]
};

export function listPlannedContent(kind: SelectionKind): readonly PlannedFeature[] {
	return CONTENT_FEATURES[kind] ?? [];
}
