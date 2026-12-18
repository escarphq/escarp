<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import ChevronDown from '@lucide/svelte/icons/chevron-down';
	import type { Snippet } from 'svelte';

	interface Props {
		title: string;
		open?: boolean;
		note?: string;
		quiet?: boolean;
		badge?: number;
		actions?: Snippet;
		children: Snippet;
	}

	let {
		title,
		open = $bindable(true),
		note,
		quiet = false,
		badge,
		actions,
		children
	}: Props = $props();

	const contentId = $props.id();
</script>

<section class={['panel-section', { quiet }]}>
	<header class="header">
		<h3 class="heading">
			<button
				type="button"
				class="toggle"
				aria-expanded={open}
				aria-controls={contentId}
				onclick={() => (open = !open)}
			>
				<span class="title">{title}</span>
				{#if badge !== undefined}
					<span class="badge">{badge}</span>
				{/if}
				<ChevronDown class={['studio-icon', 'chevron', { closed: !open }]} aria-hidden="true" />
			</button>
		</h3>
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
		position: relative;
		display: flex;
		align-items: center;
		justify-content: flex-end;
		block-size: var(--studio-panel-header-height);
		padding-inline-end: calc(
			var(--studio-section-padding) + var(--studio-icon-size-sm) + var(--studio-gap-2)
		);
	}

	.heading {
		font: inherit;
	}

	.toggle {
		position: absolute;
		inset: 0;
		display: flex;
		align-items: center;
		gap: var(--studio-gap-3);
		padding-inline: var(--studio-section-padding);
		color: var(--studio-text);
		text-align: start;
	}

	.title {
		overflow: hidden;
		font-size: var(--studio-font-size-sm);
		font-weight: var(--font-weight-semibold);
		text-overflow: ellipsis;
		white-space: nowrap;
	}

	.badge {
		color: var(--studio-text-subtle);
		font-size: var(--studio-font-size-sm);
		font-variant-numeric: tabular-nums;
	}

	.toggle :global(.chevron) {
		margin-inline-start: auto;
		inline-size: var(--studio-icon-size-sm);
		block-size: var(--studio-icon-size-sm);
		color: var(--studio-text-subtle);
		transition: transform var(--studio-duration) var(--easing-standard);
	}

	.toggle:hover :global(.chevron) {
		color: var(--studio-text-muted);
	}

	.toggle :global(.chevron.closed) {
		transform: rotate(-90deg);
	}

	.actions {
		position: relative;
		display: flex;
		gap: var(--studio-gap-1);
	}

	.content {
		display: grid;
		gap: var(--studio-gap-3);
		padding: 0 var(--studio-section-padding) var(--studio-section-padding);
	}

	.content[hidden] {
		display: none;
	}

	.note {
		color: var(--studio-text-subtle);
		font-size: var(--studio-font-size-sm);
		line-height: var(--line-height-snug);
	}

	.quiet .title {
		color: var(--studio-text-muted);
	}
</style>
