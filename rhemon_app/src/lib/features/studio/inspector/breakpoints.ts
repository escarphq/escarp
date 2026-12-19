// SPDX-License-Identifier: AGPL-3.0-only

import Monitor from '@lucide/svelte/icons/monitor';
import Smartphone from '@lucide/svelte/icons/smartphone';
import Tablet from '@lucide/svelte/icons/tablet';
import type { Breakpoint } from '#lib/features/documents/types.ts';
import type { StudioIcon } from '../ui/icon.ts';

export const BREAKPOINT_ICONS: Readonly<Record<Breakpoint, StudioIcon>> = {
	wide: Monitor,
	medium: Tablet,
	compact: Smartphone
};

export interface BreakpointItem {
	breakpoint: Breakpoint;
	detail: string;
	muted: boolean;
}
