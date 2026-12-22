<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { RHEMON_STUDIO_ENABLED } from '$app/env/public';
	import Button from '#lib/components/ui/Button.svelte';
	import { resolveRevisionPath } from '#lib/features/articles/address.ts';
	import type { RevisionInfo } from '#lib/features/articles/api.ts';
	import { getAccountSession } from '#lib/features/auth/account-session.svelte.ts';
	import { m } from '#lib/paraglide/messages.js';
	import type { Comparison } from './api.ts';
	import RevertDialog from './RevertDialog.svelte';

	interface Props {
		comparison: Comparison;
		olderVersion: RevisionInfo;
	}

	let { comparison, olderVersion }: Props = $props();

	const session = getAccountSession();

	let open = $state(false);
</script>

{#if RHEMON_STUDIO_ENABLED && session.status === 'signed-in'}
	<section aria-label={m.comparison_revert_title()}>
		<p>
			{m.comparison_revert_explanation()}
			{m.comparison_restore_explanation()}
			<a href={resolveRevisionPath(comparison.article, olderVersion.id)}>
				{m.comparison_restore_link()}
			</a>
		</p>
		<Button class="revert-button" aria-haspopup="dialog" onclick={() => (open = true)}>
			{m.comparison_revert_action()}
		</Button>
	</section>
	{#if open}
		<RevertDialog {comparison} onclose={() => (open = false)} />
	{/if}
{/if}

<style>
	section {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		justify-content: space-between;
		gap: var(--space-2) var(--space-6);
	}

	p {
		flex: 1 1 18rem;
		max-inline-size: var(--measure-reading);
		color: var(--color-text-muted);
		font-size: var(--font-size-meta);
	}

	section > :global(.revert-button) {
		min-block-size: var(--size-control-sm);
		padding-inline: var(--space-3);
		font-size: var(--font-size-sm);
	}
</style>
