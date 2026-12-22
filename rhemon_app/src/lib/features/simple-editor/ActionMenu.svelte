<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import ChevronDown from '@lucide/svelte/icons/chevron-down';
	import type { HTMLButtonAttributes } from 'svelte/elements';
	import { Menu } from '#lib/components/ui/menu.svelte.ts';
	import type { StudioIcon } from '#lib/features/studio/ui/icon.ts';
	import { tooltip } from '#lib/features/studio/ui/tooltip.ts';
	import { keepInViewport, type ActionMenuEntry } from './action-menu.ts';

	interface Props extends Omit<HTMLButtonAttributes, 'class'> {
		label: string;
		icon: StudioIcon;
		text?: string;
		hint?: string;
		align?: 'start' | 'end';
		entries: () => readonly ActionMenuEntry[];
	}

	let { label, icon: Icon, text, hint, align = 'start', entries, ...rest }: Props = $props();

	const menu = new Menu();
	const listId = $props.id();

	const listed = $derived(menu.open ? entries() : []);

	function run(entry: ActionMenuEntry) {
		if (entry.disabled) return;
		menu.close({ restoreFocus: true });
		entry.run();
	}
</script>

<div class="menu" bind:this={menu.container}>
	<button
		{...rest}
		type="button"
		bind:this={menu.trigger}
		class={['trigger', { text: text !== undefined }]}
		aria-label={label}
		aria-haspopup="menu"
		aria-expanded={menu.open}
		aria-controls={menu.open ? listId : undefined}
		{@attach tooltip(text === undefined || hint ? { label, detail: hint } : undefined)}
		onmousedown={(event) => event.preventDefault()}
		onclick={menu.toggle}
		onkeydown={menu.handleTriggerKeydown}
	>
		<Icon class="studio-icon" aria-hidden="true" />
		{#if text !== undefined}
			<span class="caption">{text}</span>
			<ChevronDown class="studio-icon chevron" aria-hidden="true" />
		{/if}
	</button>
	{#if menu.open}
		<div
			bind:this={menu.list}
			{@attach keepInViewport}
			id={listId}
			class={['list', align]}
			role="menu"
			aria-label={label}
			tabindex="-1"
			onkeydown={menu.handleListKeydown}
		>
			{#each listed as entry (entry.id)}
				<button
					type="button"
					class={['entry', { destructive: entry.destructive }]}
					role={entry.pressed === undefined ? 'menuitem' : 'menuitemcheckbox'}
					aria-checked={entry.pressed}
					aria-disabled={entry.disabled || undefined}
					tabindex="-1"
					data-entry={entry.id}
					onclick={() => run(entry)}
				>
					{#if entry.icon}
						<entry.icon class="studio-icon" aria-hidden="true" />
					{/if}
					{entry.label}
					{#if entry.disabled && entry.reason}
						<span class="reason">{entry.reason}</span>
					{/if}
				</button>
			{/each}
		</div>
	{/if}
</div>

<style>
	.menu {
		position: relative;
		display: inline-grid;
	}

	.trigger {
		display: inline-flex;
		align-items: center;
		justify-content: center;
		gap: var(--space-1);
		min-inline-size: var(--studio-control-height);
		min-block-size: var(--studio-control-height);
		border-radius: var(--studio-radius);
		color: var(--color-text-muted);
		transition: background-color var(--duration-fast) var(--easing-standard);
	}

	.trigger.text {
		padding-inline: var(--space-2);
		color: var(--color-text);
		font-weight: var(--font-weight-medium);
	}

	.trigger:hover,
	.trigger[aria-expanded='true'] {
		background-color: var(--color-surface-muted);
		color: var(--color-text);
	}

	.trigger :global(.chevron) {
		inline-size: var(--font-size-sm);
		block-size: var(--font-size-sm);
	}

	.list {
		position: absolute;
		inset-block-start: calc(100% + var(--space-1));
		z-index: var(--studio-layer-menu);
		display: grid;
		inline-size: max-content;
		min-inline-size: 12rem;
		max-inline-size: calc(100vw - 2 * var(--space-4));
		padding: var(--space-1);
		border: var(--border-width-thin) solid var(--color-border);
		border-radius: var(--radius-md);
		background-color: var(--color-surface);
		box-shadow: var(--shadow-md);
		font-family: var(--font-family-sans);
		font-size: var(--font-size-sm);
		line-height: var(--line-height-snug);
	}

	.start {
		inset-inline-start: 0;
	}

	.end {
		inset-inline-end: 0;
	}

	.entry {
		display: flex;
		align-items: center;
		gap: var(--space-3);
		min-block-size: var(--size-control-sm);
		padding: var(--space-1) var(--space-3);
		border-radius: var(--radius-sm);
		color: var(--color-text);
		text-align: start;
	}

	.entry :global(.studio-icon) {
		color: var(--color-text-muted);
	}

	.entry:hover:not([aria-disabled]),
	.entry:focus-visible {
		background-color: var(--color-surface-muted);
	}

	.entry[aria-checked='true'] {
		color: var(--color-accent);
		font-weight: var(--font-weight-semibold);
	}

	.entry.destructive,
	.entry.destructive :global(.studio-icon) {
		color: var(--color-danger);
	}

	.reason {
		color: var(--color-text-muted);
		font-size: var(--font-size-xs);
	}

	.entry[aria-disabled],
	.entry[aria-disabled] :global(.studio-icon) {
		opacity: 0.55;
		cursor: not-allowed;
	}

	@media (width < 40rem) {
		.trigger.text .caption,
		.trigger.text :global(.chevron) {
			display: none;
		}

		.trigger.text {
			padding-inline: 0;
		}
	}
</style>
