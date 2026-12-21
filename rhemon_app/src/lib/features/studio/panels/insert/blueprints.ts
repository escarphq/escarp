// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';
import type { NodeId, TextBlock } from '#lib/features/documents/types.ts';
import type { Insertion } from '../../canvas/placement.ts';

export type CreateId = () => NodeId;

export const NEW_SECTION_TITLE = 'New section';

const HEADING_HEIGHT = 48;
const TEXT_HEIGHT = 32;
const FORMULA_HEIGHT = 64;
const CHART_HEIGHT = 360;
const MAX_CHART_WIDTH = 640;

export function createSectionInsertion(createId: CreateId): Insertion {
	const sectionId = createId();
	const headingId = createId();
	return {
		label: m.studio_history_insert_section(),
		nodeId: sectionId,
		nodes: {
			[sectionId]: { type: 'section', children: [headingId] },
			[headingId]: { type: 'heading', content: [{ type: 'text', text: NEW_SECTION_TITLE }] }
		},
		placed: [{ id: headingId, measure: ({ width }) => ({ width, height: HEADING_HEIGHT }) }]
	};
}

function createTextBlockInsertion(label: string, nodeId: NodeId, block: TextBlock): Insertion {
	return {
		label,
		nodeId,
		nodes: { [nodeId]: { type: 'text', blocks: [block] } },
		placed: [{ id: nodeId, measure: ({ width }) => ({ width, height: TEXT_HEIGHT }) }]
	};
}

export function createTextInsertion(createId: CreateId): Insertion {
	const block: TextBlock = { id: createId(), type: 'paragraph', content: [] };
	return createTextBlockInsertion(m.studio_history_insert_text(), createId(), block);
}

export function createListInsertion(createId: CreateId): Insertion {
	const block: TextBlock = {
		id: createId(),
		type: 'list',
		ordered: false,
		items: [{ id: createId(), content: [] }]
	};
	return createTextBlockInsertion(m.studio_history_insert_list(), createId(), block);
}

export function createFormulaInsertion(createId: CreateId): Insertion {
	const nodeId = createId();
	return {
		label: m.studio_history_insert_formula(),
		nodeId,
		nodes: { [nodeId]: { type: 'formula', tex: '' } },
		placed: [{ id: nodeId, measure: ({ width }) => ({ width, height: FORMULA_HEIGHT }) }]
	};
}

export function createChartInsertion(createId: CreateId): Insertion {
	const nodeId = createId();
	return {
		label: m.studio_history_insert_chart(),
		nodeId,
		nodes: { [nodeId]: { type: 'chart', chart: 'bar', title: '', categories: [], series: [] } },
		placed: [
			{
				id: nodeId,
				measure: ({ width }) => ({ width: Math.min(width, MAX_CHART_WIDTH), height: CHART_HEIGHT })
			}
		]
	};
}
