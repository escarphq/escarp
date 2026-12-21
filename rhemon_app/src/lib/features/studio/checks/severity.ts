// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';
import CircleCheck from '@lucide/svelte/icons/circle-check';
import CircleX from '@lucide/svelte/icons/circle-x';
import Info from '@lucide/svelte/icons/info';
import TriangleAlert from '@lucide/svelte/icons/triangle-alert';
import type { StudioIcon } from '../ui/icon.ts';
import type { DiagnosticSeverity } from './diagnostics.ts';

export const SEVERITY_ICONS: Readonly<Record<DiagnosticSeverity, StudioIcon>> = {
	error: CircleX,
	warning: TriangleAlert,
	info: Info
};

export const SEVERITY_LABELS: Readonly<Record<DiagnosticSeverity, string>> = {
	get error() {
		return m.studio_severity_error();
	},
	get warning() {
		return m.studio_severity_warning();
	},
	get info() {
		return m.studio_severity_note();
	}
};

export const NO_ISSUES_ICON: StudioIcon = CircleCheck;
