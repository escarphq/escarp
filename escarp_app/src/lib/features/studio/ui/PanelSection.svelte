<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import ChevronRight from '@lucide/svelte/icons/chevron-right';
	import type { Snippet } from 'svelte';

	interface Props {
		title: string;
		open?: boolean;
		note?: string;
		actions?: Snippet;
		children: Snippet;
	}

	let { title, open = $bindable(true), note, actions, children }: Props = $props();

	const contentId = $props.id();
</script>

<section class="panel-section">
	<header class="header">
		<button
			type="button"
			class="toggle"
			aria-expanded={open}
			aria-controls={contentId}
			onclick={() => (open = !open)}
		>
			<ChevronRight class={['studio-icon', 'chevron', { open }]} aria-hidden="true" />
			<h3 class="title">{title}</h3>
		</button>
		{#if actions}
			<div class="actions">{@render actions()}</div>
		{/if}
	</header>
	<div id={contentId} class="content" hidden={!open}>
		{#if note}
			<p class="note">{note}</p>
		{/if}
		{@render children()}
	</div>
</section>

<style>
	.panel-section {
		border-block-end: 1px solid var(--studio-border);
	}

	.header {
		display: flex;
		align-items: center;
		gap: var(--studio-gap-2);
		block-size: 2rem;
		padding-inline: var(--studio-gap-3) var(--studio-gap-4);
	}

	.toggle {
		display: flex;
		flex: 1;
		align-items: center;
		gap: var(--studio-gap-2);
		min-inline-size: 0;
		block-size: 100%;
		color: var(--studio-text);
		text-align: start;
	}

	.toggle :global(.chevron) {
		inline-size: var(--studio-icon-size-sm);
		block-size: var(--studio-icon-size-sm);
		color: var(--studio-text-subtle);
		transition: transform var(--studio-duration) var(--easing-standard);
	}

	.toggle :global(.chevron.open) {
		transform: rotate(90deg);
	}

	.title {
		overflow: hidden;
		font-size: var(--studio-font-size);
		font-weight: var(--font-weight-semibold);
		line-height: inherit;
		text-overflow: ellipsis;
		white-space: nowrap;
	}

	.actions {
		display: flex;
		gap: var(--studio-gap-1);
	}

	.content {
		display: grid;
		gap: var(--studio-gap-3);
		padding: 0 var(--studio-gap-5) var(--studio-gap-5);
	}

	.content[hidden] {
		display: none;
	}

	.note {
		color: var(--studio-text-subtle);
		font-size: var(--studio-font-size-sm);
		line-height: var(--line-height-snug);
	}
</style>
