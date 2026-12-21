// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';
import type { SelectionKind } from './selection-kind.ts';

export interface PlannedFeature {
	title: string;
	reason: string;
}

const TYPOGRAPHY: PlannedFeature = {
	get title() {
		return m.studio_planned_typography_title();
	},
	get reason() {
		return m.studio_planned_typography_reason();
	}
};
const SPACING: PlannedFeature = {
	get title() {
		return m.studio_planned_spacing_title();
	},
	get reason() {
		return m.studio_planned_node_styles();
	}
};
const STROKE: PlannedFeature = {
	get title() {
		return m.studio_planned_stroke_title();
	},
	get reason() {
		return m.studio_planned_node_styles();
	}
};
const CORNER_RADIUS: PlannedFeature = {
	get title() {
		return m.studio_planned_corner_radius_title();
	},
	get reason() {
		return m.studio_planned_node_styles();
	}
};
const EFFECTS: PlannedFeature = {
	get title() {
		return m.studio_planned_effects_title();
	},
	get reason() {
		return m.studio_planned_node_styles();
	}
};
const DATA_BINDINGS: PlannedFeature = {
	get title() {
		return m.studio_planned_data_bindings_title();
	},
	get reason() {
		return m.studio_planned_data_bindings_reason();
	}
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
