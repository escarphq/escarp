// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';
import AlignVerticalJustifyCenter from '@lucide/svelte/icons/align-vertical-justify-center';
import AlignVerticalJustifyEnd from '@lucide/svelte/icons/align-vertical-justify-end';
import AlignVerticalJustifyStart from '@lucide/svelte/icons/align-vertical-justify-start';
import TextAlignCenter from '@lucide/svelte/icons/text-align-center';
import TextAlignEnd from '@lucide/svelte/icons/text-align-end';
import TextAlignStart from '@lucide/svelte/icons/text-align-start';
import type { CellAlign, CellVerticalAlign } from '#lib/features/documents/types.ts';
import type { StudioIcon } from '../ui/icon.ts';

interface AlignOption<Value> {
	value: Value;
	label: string;
	icon: StudioIcon;
}

export const CELL_ALIGNS: readonly AlignOption<CellAlign>[] = [
	{
		value: 'start',
		get label() {
			return m.studio_table_align_start();
		},
		icon: TextAlignStart
	},
	{
		value: 'center',
		get label() {
			return m.studio_table_align_center();
		},
		icon: TextAlignCenter
	},
	{
		value: 'end',
		get label() {
			return m.studio_table_align_end();
		},
		icon: TextAlignEnd
	}
];

export const CELL_VERTICAL_ALIGNS: readonly AlignOption<CellVerticalAlign>[] = [
	{
		value: 'top',
		get label() {
			return m.studio_table_align_top();
		},
		icon: AlignVerticalJustifyStart
	},
	{
		value: 'middle',
		get label() {
			return m.studio_table_align_middle();
		},
		icon: AlignVerticalJustifyCenter
	},
	{
		value: 'bottom',
		get label() {
			return m.studio_table_align_bottom();
		},
		icon: AlignVerticalJustifyEnd
	}
];
