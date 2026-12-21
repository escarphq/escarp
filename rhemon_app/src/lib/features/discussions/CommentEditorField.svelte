<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import Bold from '@lucide/svelte/icons/bold';
	import Code from '@lucide/svelte/icons/code';
	import Italic from '@lucide/svelte/icons/italic';
	import Link from '@lucide/svelte/icons/link';
	import List from '@lucide/svelte/icons/list';
	import ListOrdered from '@lucide/svelte/icons/list-ordered';
	import { onMount, tick, type Component } from 'svelte';
	import { findLinkHref, findListKind, isMarkActive } from '#lib/features/studio/text/commands.ts';
	import { isApplePlatform } from '#lib/features/studio/core/commands.ts';
	import { m } from '#lib/paraglide/messages.js';
	import {
		COUNTER_THRESHOLD,
		MAX_COMMENT_CHARACTERS,
		countCommentCharacters,
		type CommentBlock
	} from './body.ts';
	import { CommentEditor } from './comment-editor.svelte.ts';
	import { commentSchema, type CommentMarkName } from './comment-document.ts';

	type ToolbarAction =
		| { id: string; label: string; icon: Component; key: string; mark: CommentMarkName }
		| { id: string; label: string; icon: Component; key: string; list: 'bulleted' | 'numbered' }
		| { id: string; label: string; icon: Component; key: string; link: true };

	interface Props {
		label: string;
		initial: readonly CommentBlock[];
		onchange: (blocks: CommentBlock[]) => void;
		onsubmit: () => void;
	}

	let { label, initial, onchange, onsubmit }: Props = $props();

	const hintId = $props.id();
	const linkErrorId = `${hintId}-link-error`;
	const apple = isApplePlatform();

	const ACTIONS: readonly ToolbarAction[] = [
		{ id: 'strong', label: m.discussion_format_bold(), icon: Bold, key: 'B', mark: 'strong' },
		{
			id: 'emphasis',
			label: m.discussion_format_italic(),
			icon: Italic,
			key: 'I',
			mark: 'emphasis'
		},
		{ id: 'code', label: m.discussion_format_code(), icon: Code, key: 'E', mark: 'code' },
		{ id: 'link', label: m.discussion_format_link(), icon: Link, key: 'K', link: true },
		{
			id: 'bulleted',
			label: m.discussion_format_bulleted(),
			icon: List,
			key: `${m.studio_key_shift()}+8`,
			list: 'bulleted'
		},
		{
			id: 'numbered',
			label: m.discussion_format_numbered(),
			icon: ListOrdered,
			key: `${m.studio_key_shift()}+7`,
			list: 'numbered'
		}
	];

	let host = $state<HTMLElement>();
	let toolbar = $state<HTMLElement>();
	let linkField = $state<HTMLInputElement>();
	let editor = $state.raw<CommentEditor>();
	let blocks = $state.raw<CommentBlock[]>([]);
	let linkInvalid = $state(false);
	let refused = $state(false);
	let activeIndex = $state(0);

	const characters = $derived(countCommentCharacters(blocks));
	const remaining = $derived(MAX_COMMENT_CHARACTERS - characters);
	const showCounter = $derived(characters >= COUNTER_THRESHOLD);
	const editorState = $derived(editor?.state);

	onMount(() => {
		if (!host) return;
		const created = new CommentEditor({
			mount: host,
			initial,
			label,
			describedBy: hintId,
			onchange: (next) => {
				blocks = next;
				refused = false;
				onchange(next);
			},
			onsubmit,
			onrefused: () => (refused = true)
		});
		editor = created;
		return () => created.destroy();
	});

	export function focus(): void {
		editor?.focusEnd();
	}

	function modifier(key: string): string {
		return apple ? `⌘${key}` : `${m.studio_key_ctrl()}+${key}`;
	}

	function isPressed(action: ToolbarAction): boolean {
		if (!editorState) return false;
		if ('mark' in action) return isMarkActive(editorState, commentSchema.marks[action.mark]);
		if ('list' in action) return findListKind(editorState) === action.list;
		return findLinkHref(editorState) !== undefined;
	}

	function isLinkUnavailable(action: ToolbarAction): boolean {
		return (
			'link' in action && !!editorState?.selection.empty && findLinkHref(editorState) === undefined
		);
	}

	function runAction(action: ToolbarAction) {
		if (!editor || isLinkUnavailable(action)) return;
		if ('mark' in action) editor.toggleMark(action.mark);
		else if ('list' in action) editor.toggleList(action.list);
		else {
			editor.requestLink();
			void tick().then(() => linkField?.focus());
		}
	}

	function moveInToolbar(event: KeyboardEvent) {
		const last = ACTIONS.length - 1;
		const moves: Record<string, number> = {
			ArrowRight: Math.min(activeIndex + 1, last),
			ArrowLeft: Math.max(activeIndex - 1, 0),
			Home: 0,
			End: last
		};
		const next = moves[event.key];
		if (next === undefined) return;
		event.preventDefault();
		activeIndex = next;
		toolbar?.querySelectorAll<HTMLElement>('button')[next]?.focus();
	}

	function submitLink() {
		if (!editor || editor.linkDraft === undefined) return;
		linkInvalid = !editor.applyLink(editor.linkDraft);
	}

	function handleLinkKeydown(event: KeyboardEvent) {
		if (event.key === 'Enter') {
			event.preventDefault();
			submitLink();
		} else if (event.key === 'Escape') {
			event.preventDefault();
			event.stopPropagation();
			linkInvalid = false;
			editor?.closeLink();
		}
	}
</script>

<div class="field">
	<div
		bind:this={toolbar}
		class="toolbar"
		role="toolbar"
		aria-label={m.discussion_format_label()}
		tabindex="-1"
		onkeydown={moveInToolbar}
	>
		{#each ACTIONS as action, index (action.id)}
			{@const Icon = action.icon}
			<button
				type="button"
				tabindex={index === activeIndex ? 0 : -1}
				aria-label={action.label}
				aria-pressed={isPressed(action)}
				aria-disabled={isLinkUnavailable(action)}
				aria-keyshortcuts={`${apple ? 'Meta' : 'Control'}+${action.key}`}
				title={`${action.label} (${modifier(action.key)})`}
				onfocus={() => (activeIndex = index)}
				onmousedown={(event) => event.preventDefault()}
				onclick={() => runAction(action)}
			>
				<Icon aria-hidden="true" />
			</button>
		{/each}
	</div>
	{#if editor?.linkDraft !== undefined}
		<div class="link-row">
			<label>
				<span class="link-label">{m.discussion_format_link_address()}</span>
				<input
					bind:this={linkField}
					bind:value={editor.linkDraft}
					type="url"
					placeholder="https://"
					spellcheck="false"
					autocomplete="off"
					aria-invalid={linkInvalid}
					aria-describedby={linkInvalid ? linkErrorId : undefined}
					oninput={() => (linkInvalid = false)}
					onkeydown={handleLinkKeydown}
				/>
			</label>
			<button type="button" class="text-button" onclick={submitLink}>
				{editor.linkDraft.trim() === ''
					? m.discussion_format_link_remove()
					: m.discussion_format_link_apply()}
			</button>
			<button
				type="button"
				class="text-button"
				onclick={() => {
					linkInvalid = false;
					editor?.closeLink();
				}}
			>
				{m.discussion_cancel()}
			</button>
		</div>
		{#if linkInvalid}
			<p id={linkErrorId} class="problem" role="alert">
				<span class="cue">{m.field_error_cue()}</span>
				{m.discussion_format_link_invalid()}
			</p>
		{/if}
	{/if}
	<div bind:this={host} class="surface"></div>
	<p id={hintId} class="hint">{m.discussion_editor_hint()}</p>
	{#if refused}
		<p class="problem" role="alert">{m.discussion_editor_refused()}</p>
	{/if}
	{#if showCounter}
		<p class={['counter', { over: remaining < 0 }]} role="status">
			{remaining >= 0
				? m.discussion_counter_left({ count: remaining })
				: m.discussion_counter_over({ count: -remaining })}
		</p>
	{/if}
</div>

<style>
	.field {
		display: grid;
		gap: var(--space-2);
		min-inline-size: 0;
	}

	.toolbar {
		display: flex;
		flex-wrap: wrap;
		gap: var(--space-1);
	}

	.toolbar button {
		display: inline-flex;
		align-items: center;
		justify-content: center;
		inline-size: var(--size-control);
		block-size: var(--size-control-sm);
		padding: 0;
		border: var(--border-width-thin) solid transparent;
		border-radius: var(--radius-md);
		background: none;
		color: var(--color-text);
		cursor: pointer;
	}

	.toolbar button:hover {
		background-color: var(--color-surface-muted);
	}

	.toolbar button[aria-pressed='true'] {
		border-color: var(--color-accent);
		background-color: var(--color-surface-muted);
		color: var(--color-accent);
	}

	.toolbar button[aria-disabled='true'] {
		color: var(--color-text-muted);
		cursor: not-allowed;
	}

	.toolbar :global(svg) {
		inline-size: var(--size-icon);
		block-size: var(--size-icon);
	}

	.link-row {
		display: flex;
		flex-wrap: wrap;
		align-items: end;
		gap: var(--space-2);
	}

	.link-row label {
		display: grid;
		flex: 1 1 14rem;
		gap: var(--space-1);
		min-inline-size: 0;
		font-size: var(--font-size-sm);
	}

	.link-row input {
		min-inline-size: 0;
		block-size: var(--size-control);
		padding-inline: var(--space-3);
		border: var(--border-width-thin) solid var(--color-control-border);
		border-radius: var(--radius-md);
		background-color: var(--color-surface);
		color: var(--color-text);
		font: inherit;
	}

	.link-row input[aria-invalid='true'] {
		border-color: var(--color-danger);
	}

	.text-button {
		min-block-size: var(--size-control);
		padding-inline: var(--space-3);
		border: var(--border-width-thin) solid var(--color-control-border);
		border-radius: var(--radius-md);
		background-color: var(--color-surface);
		color: var(--color-text);
		font: inherit;
		cursor: pointer;
	}

	.surface :global(.ProseMirror) {
		min-block-size: 6rem;
		max-block-size: 24rem;
		overflow-y: auto;
		padding: var(--space-3);
		border: var(--border-width-thin) solid var(--color-control-border);
		border-radius: var(--radius-md);
		background-color: var(--color-surface);
		color: var(--color-text);
		line-height: var(--line-height-normal);
		white-space: pre-wrap;
		overflow-wrap: anywhere;
	}

	.surface :global(.ProseMirror:focus-visible) {
		outline: var(--border-width-thick) solid var(--color-focus-ring);
		outline-offset: calc(-1 * var(--border-width-thick));
	}

	.surface :global(.ProseMirror p),
	.surface :global(.ProseMirror ul),
	.surface :global(.ProseMirror ol) {
		margin: 0;
	}

	.surface :global(.ProseMirror > * + *) {
		margin-block-start: var(--space-2);
	}

	.surface :global(.ProseMirror ul),
	.surface :global(.ProseMirror ol) {
		padding-inline-start: var(--space-5);
	}

	.surface :global(.ProseMirror code) {
		padding-inline: var(--space-1);
		border-radius: var(--radius-sm);
		background-color: var(--color-surface-muted);
		font-size: 0.9em;
	}

	.surface :global(.ProseMirror a) {
		color: var(--color-accent);
		text-decoration: underline;
	}

	.hint,
	.counter {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	.counter.over,
	.problem {
		color: var(--color-danger);
		font-size: var(--font-size-sm);
	}

	.counter.over {
		font-weight: var(--font-weight-semibold);
	}

	.cue {
		font-weight: var(--font-weight-semibold);
	}

	@media (forced-colors: active) {
		.toolbar button[aria-pressed='true'] {
			border-color: Highlight;
		}
	}
</style>
