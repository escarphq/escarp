<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import '#lib/features/studio/studio.css';
	import './editor.css';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import PageFrame from '#lib/components/encyclopedia/PageFrame.svelte';
	import PageHeading from '#lib/components/encyclopedia/PageHeading.svelte';
	import Button from '#lib/components/ui/Button.svelte';
	import DraftList from '#lib/features/studio/drafts/DraftList.svelte';
	import { EDIT_ROUTES } from '#lib/features/studio/editor-routes.ts';
	import { m } from '#lib/paraglide/messages.js';
</script>

<PageFrame title={m.simple_start_title()}>
	<PageHeading title={m.simple_start_title()} lead={m.simple_start_intro()}>
		{#snippet actions()}
			<Button onclick={() => void goto(resolve('/edit/drafts/new'))}>{m.simple_start_new()}</Button>
		{/snippet}
	</PageHeading>
	<div class="studio simple-controls start-drafts">
		<DraftList routes={EDIT_ROUTES} emptyText={m.simple_start_empty()} headingLevel={2} />
	</div>
	<p class="studio-link"><a href={resolve('/studio')}>{m.simple_start_studio()}</a></p>
</PageFrame>

<style>
	.start-drafts {
		margin-block-start: var(--space-4);
		padding-block-start: var(--space-3);
		border-block-start: var(--border-width-thin) solid var(--color-rule);
	}

	.start-drafts :global(.drafts h2) {
		font-size: var(--font-size-section);
		line-height: var(--line-height-snug);
	}

	.start-drafts :global(.drafts ul) {
		max-block-size: none;
		overflow: visible;
	}

	.start-drafts :global(.drafts li) {
		border-block-start: var(--border-width-thin) solid var(--color-border);
	}

	.start-drafts :global(.drafts .entry) {
		grid-template-columns: minmax(0, 1fr) auto;
		align-items: baseline;
		gap: 0 var(--space-4);
		padding: var(--space-2) 0;
	}

	.start-drafts :global(.drafts .entry:hover) {
		background-color: transparent;
	}

	.start-drafts :global(.drafts .title) {
		color: var(--color-accent);
		font-size: var(--font-size-md);
		white-space: normal;
		overflow-wrap: anywhere;
	}

	.start-drafts :global(.drafts .entry:hover .title) {
		text-decoration: underline;
	}

	.start-drafts :global(.drafts .meta),
	.start-drafts :global(.drafts .unsaved) {
		font-size: var(--font-size-meta);
	}

	.start-drafts :global(.drafts .unsaved) {
		grid-column: 1 / -1;
	}

	.studio-link {
		margin-block-start: var(--space-5);
		font-size: var(--font-size-sm);
	}

	@media (width < 48rem) {
		.start-drafts :global(.drafts .entry) {
			grid-template-columns: minmax(0, 1fr);
		}
	}
</style>
