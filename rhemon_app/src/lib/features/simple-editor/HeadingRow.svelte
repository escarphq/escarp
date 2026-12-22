<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import ArrowDown from '@lucide/svelte/icons/arrow-down';
	import ArrowUp from '@lucide/svelte/icons/arrow-up';
	import HeadingOff from '@lucide/svelte/icons/remove-formatting';
	import IndentDecrease from '@lucide/svelte/icons/indent-decrease';
	import IndentIncrease from '@lucide/svelte/icons/indent-increase';
	import Trash2 from '@lucide/svelte/icons/trash-2';
	import { hasInlineContent, toPlainText } from '#lib/features/documents/content.ts';
	import type { StudioIcon } from '#lib/features/studio/ui/icon.ts';
	import { m } from '#lib/paraglide/messages.js';
	import type { ActionMenuEntry } from './action-menu.ts';
	import { createCitationLabeler } from './citation-marks.ts';
	import EditableField from './EditableField.svelte';
	import EditorRowFrame from './EditorRowFrame.svelte';
	import type { HeadingRow } from './outline.ts';
	import { getSimpleEditor, type SectionChange } from './simple-editor.svelte.ts';
	import StaticInlines from './StaticInlines.svelte';
	import { isRowLocked } from './structure.ts';

	interface Props {
		row: HeadingRow;
	}

	const CHANGES: readonly { change: SectionChange; label: () => string; icon: StudioIcon }[] = [
		{ change: 'up', label: m.simple_row_section_up, icon: ArrowUp },
		{ change: 'down', label: m.simple_row_section_down, icon: ArrowDown },
		{ change: 'indent', label: m.simple_row_indent, icon: IndentIncrease },
		{ change: 'outdent', label: m.simple_row_outdent, icon: IndentDecrease },
		{ change: 'remove-heading', label: m.simple_row_remove_heading, icon: HeadingOff },
		{ change: 'delete', label: m.simple_row_delete_section, icon: Trash2 }
	];

	let { row }: Props = $props();

	const simple = getSimpleEditor();

	const content = $derived(simple.session.document.nodes[row.id].content);
	const isTitle = $derived(row.level === 1);
	const title = $derived(toPlainText(content).trim() || m.simple_heading_untitled());
	const labelCitation = $derived(createCitationLabeler(simple.session.document));

	function listActions(): ActionMenuEntry[] {
		const { sectionId } = row;
		if (sectionId === undefined) return [];
		const reason = isRowLocked(simple.outline, row) ? m.simple_locked_canvas() : undefined;
		return CHANGES.map(({ change, label, icon }) => ({
			id: change,
			label: label(),
			icon,
			destructive: change === 'delete',
			disabled: !simple.isSectionChangeAvailable(sectionId, change),
			reason,
			run: () => simple.changeSection(sectionId, change)
		}));
	}
</script>

<EditorRowFrame
	{row}
	actionsLabel={m.simple_row_section_actions({ title })}
	actions={row.sectionId === undefined ? undefined : listActions}
>
	<div role="heading" aria-level={row.level}>
		<EditableField
			target={{ id: row.id }}
			class="heading-{row.level}"
			label={isTitle ? m.simple_title_label() : m.simple_heading_label({ level: row.level })}
			placeholder={isTitle ? m.simple_title_placeholder() : m.simple_heading_placeholder()}
			empty={!hasInlineContent(content)}
		>
			<StaticInlines {content} {labelCitation} />
		</EditableField>
	</div>
</EditorRowFrame>
