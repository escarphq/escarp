// SPDX-License-Identifier: AGPL-3.0-only

import ClipboardList from '@lucide/svelte/icons/clipboard-list';
import Heading2 from '@lucide/svelte/icons/heading-2';
import Heading3 from '@lucide/svelte/icons/heading-3';
import Image from '@lucide/svelte/icons/image';
import List from '@lucide/svelte/icons/list';
import ListOrdered from '@lucide/svelte/icons/list-ordered';
import Pilcrow from '@lucide/svelte/icons/pilcrow';
import type { StudioIcon } from '#lib/features/studio/ui/icon.ts';
import { m } from '#lib/paraglide/messages.js';
import type { SimpleEditor } from './simple-editor.svelte.ts';

export interface InsertableBlock {
	id: string;
	label: () => string;
	icon: StudioIcon;
	isAvailable?: (simple: SimpleEditor) => boolean;
	insert: (simple: SimpleEditor) => void;
}

export const INSERTABLE_BLOCKS: readonly InsertableBlock[] = [
	{
		id: 'section',
		label: m.simple_insert_section,
		icon: Heading2,
		insert: (simple) => void simple.insertSection('section')
	},
	{
		id: 'subsection',
		label: m.simple_insert_subsection,
		icon: Heading3,
		isAvailable: (simple) => simple.subsectionAvailable,
		insert: (simple) => void simple.insertSection('subsection')
	},
	{
		id: 'text',
		label: m.simple_insert_text,
		icon: Pilcrow,
		insert: (simple) => void simple.insertText()
	},
	{
		id: 'bulleted-list',
		label: m.studio_format_bulleted,
		icon: List,
		insert: (simple) => void simple.insertList(false)
	},
	{
		id: 'numbered-list',
		label: m.studio_format_numbered,
		icon: ListOrdered,
		insert: (simple) => void simple.insertList(true)
	},
	{
		id: 'image',
		label: m.simple_insert_image,
		icon: Image,
		insert: (simple) => simple.requestImage()
	},
	{
		id: 'facts',
		label: m.simple_insert_facts,
		icon: ClipboardList,
		insert: (simple) => void simple.insertFacts()
	}
];
