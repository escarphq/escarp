// SPDX-License-Identifier: AGPL-3.0-only

import type { HeadingLevel } from '#lib/features/documents/headings.ts';
import type { DocumentNode, FontFamily } from '#lib/features/documents/types.ts';

export interface DefaultTypography {
	font: FontFamily;
	size: number;
	weight: number;
	lineHeight: number;
}

const HEADING_SIZES: Readonly<Partial<Record<HeadingLevel, number>>> = { 1: 40, 2: 22, 3: 18 };
const DEEP_HEADING_SIZE = 16;

const BODY: DefaultTypography = { font: 'reading', size: 17, weight: 400, lineHeight: 1.7 };
const COMPACT: DefaultTypography = { font: 'sans', size: 14, weight: 400, lineHeight: 1.35 };

export function findDefaultTypography(
	node: DocumentNode,
	level: HeadingLevel | undefined
): DefaultTypography {
	if (node.type === 'heading') {
		const size = (level && HEADING_SIZES[level]) ?? DEEP_HEADING_SIZE;
		return { font: 'sans', size, weight: 600, lineHeight: 1.15 };
	}
	return node.type === 'facts' || node.type === 'table' ? COMPACT : BODY;
}
