// SPDX-License-Identifier: AGPL-3.0-only

import { BookOpen, Cog, Landmark, Leaf, MapPin, Palette } from '@lucide/svelte';
import type { Component } from 'svelte';

type SubjectIcon = Component<{ class?: string; 'aria-hidden'?: boolean | 'true' | 'false' }>;

const SUBJECT_ICONS: Readonly<Record<string, SubjectIcon>> = {
	Culture: Palette,
	History: Landmark,
	Nature: Leaf,
	Places: MapPin,
	Technology: Cog
};

export function resolveSubjectIcon(subject: string): SubjectIcon {
	return SUBJECT_ICONS[subject] ?? BookOpen;
}
