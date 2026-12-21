<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { Info } from '@lucide/svelte';
	import { formatZonedDateTime } from '#lib/features/account-settings/format.ts';
	import { getAccountSession } from '#lib/features/auth/account-session.svelte.ts';
	import InlineMessage from '#lib/i18n/InlineMessage.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { loadOwnRestriction, type OwnRestriction } from './api.ts';

	const titleId = $props.id();
	const session = getAccountSession();
	const accountId = $derived(session.status === 'signed-in' ? session.account?.id : undefined);

	let loaded = $state.raw<{ accountId: string; restriction: OwnRestriction | null } | null>(null);

	const restriction = $derived(
		loaded && loaded.accountId === accountId ? loaded.restriction : null
	);

	$effect(() => {
		if (accountId === undefined) return;
		const requested = accountId;
		const request = new AbortController();
		void loadOwnRestriction(request.signal).then((result) => {
			if (request.signal.aborted || !result.ok) return;
			loaded = { accountId: requested, restriction: result.value.restriction };
		});
		return () => request.abort();
	});
</script>

{#if restriction}
	<aside aria-labelledby={titleId}>
		<div class="content">
			<Info class="restriction-icon" aria-hidden="true" />
			<div class="text">
				<p id={titleId} class="title">
					{restriction.expiresAt
						? m.restriction_until({ date: formatZonedDateTime(restriction.expiresAt) })
						: m.restriction_title()}
				</p>
				<p>
					<InlineMessage message={(reason: string) => m.restriction_reason({ reason })}>
						<bdi>{restriction.reason}</bdi>
					</InlineMessage>
				</p>
				<details>
					<summary>{m.restriction_possible_summary()}</summary>
					<p>{m.restriction_possible()}</p>
				</details>
			</div>
		</div>
	</aside>
{/if}

<style>
	aside {
		border-block-end: var(--border-width-thin) solid var(--color-border);
		background-color: var(--color-surface-muted);
		font-size: var(--font-size-sm);
	}

	.content {
		display: flex;
		gap: var(--space-3);
		max-inline-size: var(--width-content);
		margin-inline: auto;
		padding: var(--space-3) var(--space-5);
	}

	.content :global(.restriction-icon) {
		flex: none;
		inline-size: var(--size-icon);
		block-size: var(--size-icon);
		margin-block-start: calc((1lh - var(--size-icon)) / 2);
		color: var(--color-warning);
	}

	.text {
		display: grid;
		gap: var(--space-1);
		min-inline-size: 0;
		max-inline-size: var(--measure-reading);
		overflow-wrap: anywhere;
	}

	.title {
		font-weight: var(--font-weight-semibold);
	}

	bdi {
		white-space: pre-line;
	}

	summary {
		inline-size: fit-content;
		color: var(--color-accent);
		cursor: pointer;
	}

	@media (width < 48rem) {
		.content {
			padding-inline: var(--space-4);
		}
	}
</style>
