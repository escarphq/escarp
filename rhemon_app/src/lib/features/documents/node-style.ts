// SPDX-License-Identifier: AGPL-3.0-only

import type { KnownNodeType, NodeStyle } from './types.ts';

export type StyleGroup = Exclude<Extract<keyof NodeStyle, string>, number>;

const BOX_STYLES: readonly StyleGroup[] = [
	'typography',
	'background',
	'border',
	'radius',
	'padding',
	'shadows'
];

export const STYLE_GROUPS: Readonly<Partial<Record<KnownNodeType, readonly StyleGroup[]>>> = {
	article: ['background'],
	profile: ['background'],
	group: ['background', 'border', 'radius', 'shadows'],
	heading: BOX_STYLES,
	text: BOX_STYLES,
	facts: BOX_STYLES,
	table: BOX_STYLES,
	formula: BOX_STYLES,
	chart: ['background', 'border', 'radius', 'padding', 'shadows'],
	figure: ['border', 'radius', 'shadows'],
	shape: ['background', 'border', 'radius', 'shadows'],
	path: ['shadows']
};
