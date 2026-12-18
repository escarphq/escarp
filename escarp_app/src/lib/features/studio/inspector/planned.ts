// SPDX-License-Identifier: AGPL-3.0-only

import type { SelectionKind } from './selection-kind.ts';

export interface PlannedFeature {
	title: string;
	reason: string;
}

const NODE_STYLES = 'Arrives with typed node styles.';

const TYPOGRAPHY: PlannedFeature = {
	title: 'Typography',
	reason: 'Uses the article typography until typed node styles arrive.'
};
const SPACING: PlannedFeature = { title: 'Spacing', reason: NODE_STYLES };
const STROKE: PlannedFeature = { title: 'Stroke', reason: NODE_STYLES };
const CORNER_RADIUS: PlannedFeature = { title: 'Corner radius', reason: NODE_STYLES };
const EFFECTS: PlannedFeature = { title: 'Opacity and effects', reason: NODE_STYLES };
const DATA_BINDINGS: PlannedFeature = {
	title: 'Data bindings',
	reason: 'Arrives with structured datasets that carry source, date and unit.'
};

const DESIGN_FEATURES: Readonly<Partial<Record<SelectionKind, readonly PlannedFeature[]>>> = {
	shape: [STROKE, CORNER_RADIUS, EFFECTS],
	figure: [CORNER_RADIUS, STROKE, EFFECTS],
	heading: [TYPOGRAPHY, SPACING],
	text: [TYPOGRAPHY, SPACING],
	facts: [TYPOGRAPHY, SPACING]
};

const CONTENT_FEATURES: Readonly<Partial<Record<SelectionKind, readonly PlannedFeature[]>>> = {
	figure: [DATA_BINDINGS],
	facts: [DATA_BINDINGS]
};

export function listPlannedDesign(kind: SelectionKind): readonly PlannedFeature[] {
	return DESIGN_FEATURES[kind] ?? [];
}

export function listPlannedContent(kind: SelectionKind): readonly PlannedFeature[] {
	return CONTENT_FEATURES[kind] ?? [];
}
