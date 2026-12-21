// SPDX-License-Identifier: AGPL-3.0-only

import AudioLines from '@lucide/svelte/icons/audio-lines';
import Box from '@lucide/svelte/icons/box';
import CalendarRange from '@lucide/svelte/icons/calendar-range';
import ChartColumn from '@lucide/svelte/icons/chart-column';
import ClipboardList from '@lucide/svelte/icons/clipboard-list';
import Code from '@lucide/svelte/icons/code';
import Columns2 from '@lucide/svelte/icons/columns-2';
import Component from '@lucide/svelte/icons/component';
import Group from '@lucide/svelte/icons/group';
import Heading1 from '@lucide/svelte/icons/heading-1';
import ImageIcon from '@lucide/svelte/icons/image';
import List from '@lucide/svelte/icons/list';
import MapIcon from '@lucide/svelte/icons/map';
import Minus from '@lucide/svelte/icons/minus';
import Pilcrow from '@lucide/svelte/icons/pilcrow';
import Puzzle from '@lucide/svelte/icons/puzzle';
import Sigma from '@lucide/svelte/icons/sigma';
import Table from '@lucide/svelte/icons/table';
import Workflow from '@lucide/svelte/icons/workflow';
import Video from '@lucide/svelte/icons/video';
import { SHAPE_KINDS } from '#lib/features/documents/shapes.ts';
import type { ShapeKind } from '#lib/features/documents/types.ts';
import type { Insertion } from '../../canvas/placement.ts';
import { describeShape, resolveShapeIcon } from '../../elements/shape-kinds.ts';
import type { StudioIcon } from '../../ui/icon.ts';
import { m } from '#lib/paraglide/messages.js';
import {
	createChartInsertion,
	createFactsInsertion,
	createFormulaInsertion,
	createListInsertion,
	createSectionInsertion,
	createTableInsertion,
	createTextInsertion,
	type CreateId
} from './blueprints.ts';

export type LibraryAction =
	| { kind: 'shape'; shape: ShapeKind }
	| { kind: 'line' }
	| {
			kind: 'content';
			create: (createId: CreateId) => Insertion;
			startsEditing?: boolean;
			opensContent?: boolean;
	  }
	| { kind: 'media' }
	| { kind: 'connector' }
	| { kind: 'unavailable'; reason: string };

export interface LibraryItem {
	id: string;
	label: string;
	description: string;
	icon: StudioIcon;
	keywords?: readonly string[];
	action: LibraryAction;
}

export type LibraryDisplay = 'compact' | 'preview';

export interface LibraryGroup {
	label: string;
	display: LibraryDisplay;
	items: readonly LibraryItem[];
}

function unavailable(describeReason: () => string): LibraryAction {
	return {
		kind: 'unavailable',
		get reason() {
			return describeReason();
		}
	};
}

const SHAPE_KEYWORDS: Readonly<Partial<Record<ShapeKind, readonly string[]>>> = {
	rectangle: ['box', 'square'],
	ellipse: ['circle'],
	diamond: ['rhombus'],
	cross: ['plus'],
	'speech-bubble': ['callout']
};

function createShapeItem(shape: ShapeKind): LibraryItem {
	return {
		id: shape,
		get label() {
			return describeShape(shape);
		},
		get description() {
			return m.studio_library_shape_description();
		},
		icon: resolveShapeIcon(shape),
		keywords: ['shape', ...(SHAPE_KEYWORDS[shape] ?? [])],
		action: { kind: 'shape', shape }
	};
}

export const LIBRARY: readonly LibraryGroup[] = [
	{
		get label() {
			return m.studio_library_group_basic();
		},
		display: 'compact',
		items: [
			{
				id: 'heading',
				get label() {
					return m.studio_library_heading_label();
				},
				get description() {
					return m.studio_library_heading_description();
				},
				icon: Heading1,
				keywords: ['section', 'title'],
				action: { kind: 'content', create: createSectionInsertion }
			},
			{
				id: 'text',
				get label() {
					return m.studio_library_text_label();
				},
				get description() {
					return m.studio_library_text_description();
				},
				icon: Pilcrow,
				keywords: ['paragraph'],
				action: { kind: 'content', create: createTextInsertion, startsEditing: true }
			},
			{
				id: 'list',
				get label() {
					return m.studio_library_list_label();
				},
				get description() {
					return m.studio_library_list_description();
				},
				icon: List,
				keywords: ['bullet'],
				action: { kind: 'content', create: createListInsertion, startsEditing: true }
			}
		]
	},
	{
		get label() {
			return m.studio_library_group_shapes();
		},
		display: 'preview',
		items: [
			...SHAPE_KINDS.map(createShapeItem),
			{
				id: 'connector',
				get label() {
					return m.studio_library_connector_label();
				},
				get description() {
					return m.studio_library_connector_description();
				},
				icon: Workflow,
				keywords: ['shape', 'arrow', 'line', 'diagram'],
				action: { kind: 'connector' }
			},
			{
				id: 'line',
				get label() {
					return m.studio_library_line_label();
				},
				get description() {
					return m.studio_library_line_description();
				},
				icon: Minus,
				keywords: ['shape', 'divider'],
				action: { kind: 'line' }
			}
		]
	},
	{
		get label() {
			return m.studio_library_group_media();
		},
		display: 'preview',
		items: [
			{
				id: 'image',
				get label() {
					return m.studio_library_image_label();
				},
				get description() {
					return m.studio_library_image_description();
				},
				icon: ImageIcon,
				keywords: ['figure', 'photo', 'upload'],
				action: { kind: 'media' }
			},
			{
				id: 'video',
				get label() {
					return m.studio_library_video_label();
				},
				get description() {
					return m.studio_library_video_description();
				},
				icon: Video,
				action: unavailable(m.studio_library_video_reason)
			},
			{
				id: 'audio',
				get label() {
					return m.studio_library_audio_label();
				},
				get description() {
					return m.studio_library_audio_description();
				},
				icon: AudioLines,
				keywords: ['sound'],
				action: unavailable(m.studio_library_audio_reason)
			}
		]
	},
	{
		get label() {
			return m.studio_library_group_data();
		},
		display: 'preview',
		items: [
			{
				id: 'facts',
				get label() {
					return m.studio_library_facts_label();
				},
				get description() {
					return m.studio_library_facts_description();
				},
				icon: ClipboardList,
				keywords: ['infobox', 'key facts'],
				action: { kind: 'content', create: createFactsInsertion, startsEditing: true }
			},
			{
				id: 'table',
				get label() {
					return m.studio_library_table_label();
				},
				get description() {
					return m.studio_library_table_description();
				},
				icon: Table,
				keywords: ['rows', 'columns', 'cells', 'spreadsheet'],
				action: { kind: 'content', create: createTableInsertion, startsEditing: true }
			},
			{
				id: 'chart',
				get label() {
					return m.studio_library_chart_label();
				},
				get description() {
					return m.studio_library_chart_description();
				},
				icon: ChartColumn,
				keywords: ['graph', 'diagram', 'bar', 'line', 'area', 'pie'],
				action: { kind: 'content', create: createChartInsertion, opensContent: true }
			},
			{
				id: 'map',
				get label() {
					return m.studio_library_map_label();
				},
				get description() {
					return m.studio_library_map_description();
				},
				icon: MapIcon,
				action: unavailable(m.studio_library_map_reason)
			},
			{
				id: 'timeline',
				get label() {
					return m.studio_library_timeline_label();
				},
				get description() {
					return m.studio_library_timeline_description();
				},
				icon: CalendarRange,
				keywords: ['history', 'dates'],
				action: unavailable(m.studio_library_timeline_reason)
			},
			{
				id: 'formula',
				get label() {
					return m.studio_library_formula_label();
				},
				get description() {
					return m.studio_library_formula_description();
				},
				icon: Sigma,
				keywords: ['math', 'equation'],
				action: { kind: 'content', create: createFormulaInsertion, startsEditing: true }
			},
			{
				id: 'code',
				get label() {
					return m.studio_library_code_label();
				},
				get description() {
					return m.studio_library_code_description();
				},
				icon: Code,
				action: unavailable(m.studio_library_code_reason)
			}
		]
	},
	{
		get label() {
			return m.studio_library_group_layout();
		},
		display: 'preview',
		items: [
			{
				id: 'group',
				get label() {
					return m.studio_library_group_label();
				},
				get description() {
					return m.studio_library_group_description();
				},
				icon: Group,
				action: unavailable(m.studio_library_group_reason)
			},
			{
				id: 'columns',
				get label() {
					return m.studio_library_columns_label();
				},
				get description() {
					return m.studio_library_columns_description();
				},
				icon: Columns2,
				keywords: ['auto layout', 'grid'],
				action: unavailable(m.studio_library_columns_reason)
			},
			{
				id: 'container',
				get label() {
					return m.studio_library_container_label();
				},
				get description() {
					return m.studio_library_container_description();
				},
				icon: Box,
				keywords: ['frame'],
				action: unavailable(m.studio_library_container_reason)
			}
		]
	},
	{
		get label() {
			return m.studio_library_group_library();
		},
		display: 'preview',
		items: [
			{
				id: 'components',
				get label() {
					return m.studio_library_components_label();
				},
				get description() {
					return m.studio_library_components_description();
				},
				icon: Component,
				action: unavailable(m.studio_library_components_reason)
			},
			{
				id: 'widgets',
				get label() {
					return m.studio_library_widgets_label();
				},
				get description() {
					return m.studio_library_widgets_description();
				},
				icon: Puzzle,
				keywords: ['interactive', 'embed'],
				action: unavailable(m.studio_library_widgets_reason)
			}
		]
	}
];

export function isPlanned(item: LibraryItem): boolean {
	return item.action.kind === 'unavailable';
}

function matchesQuery(item: LibraryItem, group: LibraryGroup, terms: readonly string[]): boolean {
	const haystack = [item.label, item.description, group.label, ...(item.keywords ?? [])]
		.join(' ')
		.toLowerCase();
	return terms.every((term) => haystack.includes(term));
}

export function filterLibrary(
	library: readonly LibraryGroup[],
	query: string
): readonly LibraryGroup[] {
	const terms = query.toLowerCase().split(/\s+/).filter(Boolean);
	if (terms.length === 0) return library;
	return library.flatMap((group) => {
		const items = group.items.filter((item) => matchesQuery(item, group, terms));
		return items.length > 0 ? [{ ...group, items }] : [];
	});
}
