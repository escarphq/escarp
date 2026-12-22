// SPDX-License-Identifier: AGPL-3.0-only

import type { Component } from 'svelte';

export type ChoiceIcon = Component<{ class?: string; 'aria-hidden'?: boolean | 'true' | 'false' }>;

export interface Choice<Value extends string> {
	value: Value;
	label: string;
	icon?: ChoiceIcon;
	lang?: string;
	dir?: 'ltr' | 'rtl';
}
