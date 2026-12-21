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
	<section aria-labelledby="revert-title">
		<h2 id="revert-title">{m.comparison_revert_title()}</h2>
		<p>{m.comparison_revert_explanation()}</p>
		<p>
			{m.comparison_restore_explanation()}
			<a href={resolveRevisionPath(comparison.article, olderVersion.id)}>
				{m.comparison_restore_link()}
			</a>
		</p>
		<div>
			<Button aria-haspopup="dialog" onclick={() => (open = true)}>
				{m.comparison_revert_action()}
			</Button>
		</div>
	</section>
	{#if open}
		<RevertDialog {comparison} onclose={() => (open = false)} />
	{/if}
{/if}

<style>
	section {
		display: grid;
		gap: var(--space-2);
		padding: var(--space-4);
		border-radius: var(--radius-md);
		background-color: var(--color-surface-muted);
	}

	h2 {
		font-size: var(--font-size-md);
	}

	p {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	div {
		margin-block-start: var(--space-1);
	}
</style>
