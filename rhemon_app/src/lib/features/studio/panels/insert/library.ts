// SPDX-License-Identifier: AGPL-3.0-only

import AudioLines from '@lucide/svelte/icons/audio-lines';
import Box from '@lucide/svelte/icons/box';
import CalendarRange from '@lucide/svelte/icons/calendar-range';
import ChartColumn from '@lucide/svelte/icons/chart-column';
import Circle from '@lucide/svelte/icons/circle';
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
import Square from '@lucide/svelte/icons/square';
import Table from '@lucide/svelte/icons/table';
import Video from '@lucide/svelte/icons/video';
import type { ShapeKind } from '#lib/features/documents/types.ts';
import type { Insertion } from '../../canvas/placement.ts';
import type { StudioIcon } from '../../ui/icon.ts';
import {
	createListInsertion,
	createSectionInsertion,
	createTextInsertion,
	type CreateId
} from './blueprints.ts';

export type LibraryAction =
	| { kind: 'shape'; shape: ShapeKind }
	| { kind: 'content'; create: (createId: CreateId) => Insertion; startsEditing?: boolean }
	| { kind: 'media' }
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

const LATER_SCHEMA = 'arrive with a later document schema.';
const VIDEO_REASON = 'Rhemon cannot store video yet.';
const AUDIO_REASON = 'Rhemon cannot store audio yet.';
const GROUP_REASON = 'Select elements on the canvas and group them.';
const COLUMNS_REASON = 'Select elements on the canvas and add an auto layout.';
const CONTAINER_REASON = `Backgrounds and padding for groups ${LATER_SCHEMA}`;
const FACTS_REASON = 'Key facts need their own editor, which is not available yet.';
const COMPONENTS_REASON = 'Components arrive with the component library.';
const WIDGETS_REASON = 'Widgets run in a sandbox that is not available yet.';

function unavailable(reason: string): LibraryAction {
	return { kind: 'unavailable', reason };
}

export const LIBRARY: readonly LibraryGroup[] = [
	{
		label: 'Basic',
		display: 'compact',
		items: [
			{
				id: 'heading',
				label: 'Heading',
				description: 'Starts a new section with its heading.',
				icon: Heading1,
				keywords: ['section', 'title'],
				action: { kind: 'content', create: createSectionInsertion }
			},
			{
				id: 'text',
				label: 'Text',
				description: 'An empty paragraph block.',
				icon: Pilcrow,
				keywords: ['paragraph'],
				action: { kind: 'content', create: createTextInsertion, startsEditing: true }
			},
			{
				id: 'list',
				label: 'List',
				description: 'A bulleted list block.',
				icon: List,
				keywords: ['bullet'],
				action: { kind: 'content', create: createListInsertion, startsEditing: true }
			}
		]
	},
	{
		label: 'Shapes',
		display: 'compact',
		items: [
			{
				id: 'rectangle',
				label: 'Rectangle',
				description: 'A decorative rectangle outside the reading order.',
				icon: Square,
				keywords: ['shape', 'box'],
				action: { kind: 'shape', shape: 'rectangle' }
			},
			{
				id: 'ellipse',
				label: 'Ellipse',
				description: 'A decorative ellipse outside the reading order.',
				icon: Circle,
				keywords: ['shape', 'circle'],
				action: { kind: 'shape', shape: 'ellipse' }
			},
			{
				id: 'line',
				label: 'Line',
				description: 'A decorative line.',
				icon: Minus,
				keywords: ['shape', 'divider'],
				action: unavailable(`Lines ${LATER_SCHEMA}`)
			}
		]
	},
	{
		label: 'Media',
		display: 'preview',
		items: [
			{
				id: 'image',
				label: 'Image',
				description: 'Choose an image from your media or upload one.',
				icon: ImageIcon,
				keywords: ['figure', 'photo', 'upload'],
				action: { kind: 'media' }
			},
			{
				id: 'video',
				label: 'Video',
				description: 'An embedded video.',
				icon: Video,
				action: unavailable(VIDEO_REASON)
			},
			{
				id: 'audio',
				label: 'Audio',
				description: 'An embedded audio recording.',
				icon: AudioLines,
				keywords: ['sound'],
				action: unavailable(AUDIO_REASON)
			}
		]
	},
	{
		label: 'Data',
		display: 'preview',
		items: [
			{
				id: 'facts',
				label: 'Facts box',
				description: 'Labelled key facts about the subject.',
				icon: ClipboardList,
				keywords: ['infobox', 'key facts'],
				action: unavailable(FACTS_REASON)
			},
			{
				id: 'table',
				label: 'Table',
				description: 'Rows and columns of data.',
				icon: Table,
				action: unavailable(`Tables ${LATER_SCHEMA}`)
			},
			{
				id: 'chart',
				label: 'Chart',
				description: 'A chart bound to a dataset.',
				icon: ChartColumn,
				keywords: ['graph'],
				action: unavailable(`Charts ${LATER_SCHEMA}`)
			},
			{
				id: 'map',
				label: 'Map',
				description: 'A map with places and regions.',
				icon: MapIcon,
				action: unavailable(`Maps ${LATER_SCHEMA}`)
			},
			{
				id: 'timeline',
				label: 'Timeline',
				description: 'Events in chronological order.',
				icon: CalendarRange,
				keywords: ['history', 'dates'],
				action: unavailable(`Timelines ${LATER_SCHEMA}`)
			},
			{
				id: 'formula',
				label: 'Formula',
				description: 'A mathematical formula.',
				icon: Sigma,
				keywords: ['math', 'equation'],
				action: unavailable(`Formulas ${LATER_SCHEMA}`)
			},
			{
				id: 'code',
				label: 'Code',
				description: 'A code block with syntax highlighting.',
				icon: Code,
				action: unavailable(`Code blocks ${LATER_SCHEMA}`)
			}
		]
	},
	{
		label: 'Layout',
		display: 'preview',
		items: [
			{
				id: 'group',
				label: 'Group',
				description: 'Groups elements so they move together.',
				icon: Group,
				action: unavailable(GROUP_REASON)
			},
			{
				id: 'columns',
				label: 'Columns',
				description: 'Arranges elements side by side.',
				icon: Columns2,
				keywords: ['auto layout', 'grid'],
				action: unavailable(COLUMNS_REASON)
			},
			{
				id: 'container',
				label: 'Container',
				description: 'A box with its own background and padding.',
				icon: Box,
				keywords: ['frame'],
				action: unavailable(CONTAINER_REASON)
			}
		]
	},
	{
		label: 'Library',
		display: 'preview',
		items: [
			{
				id: 'components',
				label: 'Components',
				description: 'Reusable designs shared between articles.',
				icon: Component,
				action: unavailable(COMPONENTS_REASON)
			},
			{
				id: 'widgets',
				label: 'Widgets',
				description: 'Interactive community widgets.',
				icon: Puzzle,
				keywords: ['interactive', 'embed'],
				action: unavailable(WIDGETS_REASON)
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
