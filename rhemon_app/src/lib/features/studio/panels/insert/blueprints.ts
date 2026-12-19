// SPDX-License-Identifier: AGPL-3.0-only

import type { NodeId } from '#lib/features/documents/types.ts';
import type { Insertion } from '../../canvas/placement.ts';

export type CreateId = () => NodeId;

export const NEW_SECTION_TITLE = 'New section';

const HEADING_HEIGHT = 48;

export function createSectionInsertion(createId: CreateId): Insertion {
	const sectionId = createId();
	const headingId = createId();
	return {
		label: 'Insert section',
		nodeId: sectionId,
		nodes: {
			[sectionId]: { type: 'section', children: [headingId] },
			[headingId]: { type: 'heading', content: [{ type: 'text', text: NEW_SECTION_TITLE }] }
		},
		placed: [{ id: headingId, measure: ({ width }) => ({ width, height: HEADING_HEIGHT }) }]
	};
}
