<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import TriangleAlert from '@lucide/svelte/icons/triangle-alert';
	import { describeDocumentStatus } from '#lib/features/studio/session/document-status.ts';
	import ActionButton from '#lib/features/studio/ui/ActionButton.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { getSimpleEditor } from './simple-editor.svelte.ts';

	const simple = getSimpleEditor();
	const { session } = simple;
	const { sync } = session;

	const status = $derived(sync.status);
	const interrupted = $derived(status.kind === 'troubled' || status.kind === 'paused');
	const description = $derived(
		describeDocumentStatus({
			status,
			revision: session.article?.revision,
			profile: null,
			canBackUp: sync.canBackUp
		})
	);
</script>

<div class="banners" role="status">
	{#if interrupted}
		<div class="banner">
			<TriangleAlert class="studio-icon" aria-hidden="true" />
			<p><strong>{description.label}.</strong> {description.detail}</p>
			{#if status.kind === 'paused'}
				<ActionButton onclick={() => (session.draftDecisionOpen = true)}>
					{m.simple_status_decide()}
				</ActionButton>
			{:else if status.kind === 'troubled' && status.trouble.retrying}
				<ActionButton onclick={() => sync.retryNow()}>{m.studio_action_try_again()}</ActionButton>
			{/if}
		</div>
	{/if}
	{#if simple.problem}
		<div class="banner">
			<TriangleAlert class="studio-icon" aria-hidden="true" />
			<p>{simple.problem}</p>
		</div>
	{/if}
</div>

<style>
	.banners {
		display: grid;
		gap: var(--space-2);
		max-inline-size: var(--row-content-width, 100%);
		font-size: var(--font-size-sm);
	}

	.banners:not(:empty) {
		margin-block-end: var(--space-4);
	}

	.banner {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: var(--space-2) var(--space-3);
		padding-block: var(--space-2);
		border-block-start: var(--border-width-thick) solid var(--color-warning);
		border-block-end: var(--border-width-thin) solid var(--color-border);
	}

	.banner :global(.studio-icon) {
		color: var(--color-warning);
	}

	p {
		flex: 1 1 14rem;
		max-inline-size: var(--measure-reading);
	}
</style>
