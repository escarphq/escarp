// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';

interface CellFill {
	color: string;
	label: () => string;
}

export const DEFAULT_CELL_FILL = '#ffc53d40';

export const CELL_FILLS: readonly CellFill[] = [
	{ color: '#7b879433', label: m.studio_table_fill_gray },
	{ color: '#e5484d33', label: m.studio_table_fill_red },
	{ color: '#f76b1533', label: m.studio_table_fill_orange },
	{ color: DEFAULT_CELL_FILL, label: m.studio_table_fill_yellow },
	{ color: '#30a46c33', label: m.studio_table_fill_green },
	{ color: '#12a59433', label: m.studio_table_fill_teal },
	{ color: '#3e63dd33', label: m.studio_table_fill_blue },
	{ color: '#8e4ec633', label: m.studio_table_fill_purple }
];
