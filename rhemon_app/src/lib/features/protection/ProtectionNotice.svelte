<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { Lock } from '@lucide/svelte';
	import { formatZonedDateTime } from '#lib/features/account-settings/format.ts';
	import { createArticleReference, type ArticleAddress } from '#lib/features/articles/address.ts';
	import { getAccountSession } from '#lib/features/auth/account-session.svelte.ts';
	import InlineMessage from '#lib/i18n/InlineMessage.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { loadProtection, type ProtectionState } from './api.ts';
	import ManageProtectionLink from './ManageProtectionLink.svelte';

	interface Props {
		address: ArticleAddress;
		loadedState?: ProtectionState | null;
	}

	let { address, loadedState = $bindable(null) }: Props = $props();

	const session = getAccountSession();
	const article = $derived(createArticleReference(address));

	let loaded = $state.raw<{ article: string; state: ProtectionState } | null>(null);

	const shown = $derived(loaded?.article === article ? loaded.state : null);
	const protection = $derived(shown?.protection);

	$effect(() => {
		loadedState = shown;
	});

	$effect(() => {
		if (session.status === 'unknown') return;
		const requested = article;
		const request = new AbortController();
		void loadProtection(requested, session.status === 'signed-in', request.signal).then(
			(result) => {
				if (request.signal.aborted) return;
				loaded = result.ok ? { article: requested, state: result.value } : null;
			}
		);
		return () => request.abort();
	});
</script>

{#if protection}
	<div class="protection" role="note">
		<Lock class="protection-icon" aria-hidden="true" />
		<div class="text">
			<p class="title">
				{protection.expiresAt
					? m.protection_until({ date: formatZonedDateTime(protection.expiresAt) })
					: m.protection_title()}
			</p>
			<p class="reason">
				<InlineMessage message={(reason: string) => m.protection_reason({ reason })}>
					<bdi>{protection.reason}</bdi>
				</InlineMessage>
			</p>
			<p>
				{shown?.canEdit ? m.protection_can_edit() : m.protection_cannot_edit()}
				<ManageProtectionLink {article} />
			</p>
		</div>
	</div>
{/if}

<style>
	.protection {
		display: flex;
		gap: var(--space-3);
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	.protection :global(.protection-icon) {
		flex: none;
		inline-size: var(--size-icon);
		block-size: var(--size-icon);
		margin-block-start: calc((1lh - var(--size-icon)) / 2);
	}

	.text {
		display: grid;
		gap: var(--space-1);
		min-inline-size: 0;
		overflow-wrap: anywhere;
	}

	.title {
		color: var(--color-text);
		font-weight: var(--font-weight-medium);
	}

	.reason {
		max-inline-size: var(--measure-reading);
	}

	bdi {
		white-space: pre-line;
	}
</style>
