<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import BookMarked from '@lucide/svelte/icons/book-marked';
	import Ellipsis from '@lucide/svelte/icons/ellipsis';
	import Link from '@lucide/svelte/icons/link';
	import Plus from '@lucide/svelte/icons/plus';
	import { findSelectedCitation } from '#lib/features/studio/text/citation-marks.ts';
	import { findLinkHref, findListKind, isMarkActive } from '#lib/features/studio/text/commands.ts';
	import IconButton from '#lib/features/studio/ui/IconButton.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import type { ActionMenuEntry } from './action-menu.ts';
	import ActionMenu from './ActionMenu.svelte';
	import { INSERTABLE_BLOCKS } from './insertable.ts';
	import { getSimpleEditor } from './simple-editor.svelte.ts';
	import {
		describeShortcut,
		findNextTool,
		LIST_TOOLS,
		MAIN_MARKS,
		MORE_MARKS,
		type MarkTool
	} from './toolbar.ts';

	const TOOL_SELECTOR = '[data-tool]';

	const simple = getSimpleEditor();
	const { apple } = simple.session;

	let element: HTMLElement | undefined = $state();
	let stop = $state<string>(MAIN_MARKS[0].mark);

	const textEditor = $derived(simple.textEditor);
	const editorState = $derived(textEditor?.state);
	const linked = $derived(editorState !== undefined && findLinkHref(editorState) !== undefined);
	const citing = $derived(
		editorState !== undefined && findSelectedCitation(editorState) !== undefined
	);
	const listKind = $derived(
		editorState && textEditor?.kind === 'text' ? findListKind(editorState) : undefined
	);
	const noTextReason = $derived(textEditor ? undefined : m.simple_toolbar_no_text());

	function isActive({ mark }: MarkTool): boolean {
		if (!editorState) return false;
		return isMarkActive(editorState, editorState.schema.marks[mark]);
	}

	function listMoreMarks(): ActionMenuEntry[] {
		return MORE_MARKS.map((tool) => ({
			id: tool.mark,
			label: tool.label(),
			icon: tool.icon,
			disabled: textEditor === undefined,
			pressed: isActive(tool),
			run: () => textEditor?.toggleMark(tool.mark)
		}));
	}

	function listInsertable(): ActionMenuEntry[] {
		return INSERTABLE_BLOCKS.map((block) => ({
			id: block.id,
			label: block.label(),
			icon: block.icon,
			disabled: block.isAvailable ? !block.isAvailable(simple) : false,
			run: () => block.insert(simple)
		}));
	}

	function listTools(): HTMLElement[] {
		return [...(element?.querySelectorAll<HTMLElement>(TOOL_SELECTOR) ?? [])];
	}

	export function focus() {
		listTools()
			.find((tool) => tool.dataset.tool === stop)
			?.focus();
	}

	function handleKeydown(event: KeyboardEvent) {
		if (event.defaultPrevented) return;
		if (event.key === 'Escape' && textEditor) {
			event.preventDefault();
			textEditor.view.focus();
			return;
		}
		const tools = listTools();
		const index = tools.findIndex((tool) => tool === event.target);
		const next = index === -1 ? undefined : findNextTool(index, tools.length, event.key);
		if (next === undefined) return;
		event.preventDefault();
		tools[next].focus();
	}

	function handleFocusIn({ target }: FocusEvent) {
		const tool = target instanceof HTMLElement ? target.dataset.tool : undefined;
		if (tool !== undefined) stop = tool;
	}

	const tabindexOf = (tool: string) => (stop === tool ? 0 : -1);
</script>

<div
	bind:this={element}
	class="toolbar"
	role="toolbar"
	tabindex="-1"
	aria-label={m.simple_toolbar_label()}
	aria-keyshortcuts="Alt+F10"
	onmousedown={(event) => event.preventDefault()}
	onkeydown={handleKeydown}
	onfocusin={handleFocusIn}
>
	{#each MAIN_MARKS as tool (tool.mark)}
		<IconButton
			icon={tool.icon}
			label={tool.label()}
			shortcut={describeShortcut(apple, tool.key)}
			pressed={isActive(tool)}
			active={isActive(tool)}
			disabled={!textEditor}
			reason={noTextReason}
			tabindex={tabindexOf(tool.mark)}
			data-tool={tool.mark}
			onclick={() => textEditor?.toggleMark(tool.mark)}
		/>
	{/each}
	<ActionMenu
		icon={Ellipsis}
		label={m.simple_toolbar_more_formatting()}
		entries={listMoreMarks}
		tabindex={tabindexOf('more')}
		data-tool="more"
	/>
	<span class="divider" aria-hidden="true"></span>
	<IconButton
		icon={Link}
		label={linked ? m.simple_link_edit_title() : m.studio_format_link()}
		shortcut={describeShortcut(apple, 'K')}
		pressed={linked}
		active={linked}
		disabled={!textEditor}
		reason={noTextReason}
		tabindex={tabindexOf('link')}
		data-tool="link"
		onclick={() => textEditor?.requestLink()}
	/>
	<IconButton
		icon={BookMarked}
		label={citing ? m.simple_citation_edit_title() : m.simple_citation_insert_title()}
		pressed={citing}
		active={citing}
		disabled={!textEditor}
		reason={noTextReason}
		tabindex={tabindexOf('cite')}
		data-tool="cite"
		onclick={() => (simple.dialog = { kind: 'citation' })}
	/>
	<span class="divider" aria-hidden="true"></span>
	{#each LIST_TOOLS as tool (tool.kind)}
		<IconButton
			icon={tool.icon}
			label={tool.label()}
			shortcut={describeShortcut(apple, tool.key, true)}
			pressed={listKind === tool.kind}
			active={listKind === tool.kind}
			disabled={textEditor?.kind !== 'text'}
			reason={m.simple_toolbar_no_list()}
			tabindex={tabindexOf(tool.kind)}
			data-tool={tool.kind}
			onclick={() => textEditor?.toggleList(tool.kind)}
		/>
	{/each}
	<span class="divider" aria-hidden="true"></span>
	<ActionMenu
		icon={Plus}
		label={m.simple_toolbar_insert()}
		text={m.simple_toolbar_insert()}
		hint={m.simple_toolbar_insert_hint()}
		entries={listInsertable}
		tabindex={tabindexOf('insert')}
		data-tool="insert"
	/>
</div>

<style>
	.toolbar {
		display: flex;
		align-items: center;
		gap: var(--space-1);
	}

	.divider {
		flex: none;
		inline-size: var(--border-width-thin);
		block-size: var(--space-4);
		margin-inline: var(--space-1);
		background-color: var(--color-border);
	}

	@media (width < 40rem) {
		.toolbar {
			flex: 1;
			justify-content: space-between;
			gap: 0;
		}

		.divider {
			display: none;
		}
	}
</style>
