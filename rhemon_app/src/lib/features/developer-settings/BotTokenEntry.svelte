<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import Button from '#lib/components/ui/Button.svelte';
	import { formatDate, formatDateTime } from '#lib/features/account-settings/format.ts';
	import StateMark from '#lib/features/console/StateMark.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import type { BotToken } from './api.ts';
	import { describeRevocationReason, describeScopes, describeTokenState } from './labels.ts';

	interface Props {
		token: BotToken;
		onrevoke: () => void;
	}

	let { token, onrevoke }: Props = $props();

	const expiry = $derived.by(() => {
		if (token.expiresAt === null) return m.settings_developer_token_no_expiry();
		const date = formatDate(token.expiresAt);
		return token.state === 'expired'
			? m.settings_developer_token_expired_on({ date })
			: m.settings_developer_token_expires({ date });
	});
</script>

<li class="token">
	<div class="text">
		<p class="name">
			<span dir="auto">{token.name}</span>
			<StateMark label={describeTokenState(token.state)} />
		</p>
		<p class="muted">
			{m.settings_developer_token_scopes({ scopes: describeScopes(token.scopes) })}
			·
			{m.settings_developer_token_ending({ characters: token.lastFour })}
		</p>
		<p class="muted">
			{m.settings_developer_token_created({ date: formatDate(token.createdAt) })}
			·
			{expiry}
			·
			{token.lastUsedAt
				? m.settings_developer_token_last_used({ date: formatDateTime(token.lastUsedAt) })
				: m.settings_developer_token_never_used()}
		</p>
		{#if token.revokedAt}
			<p class="muted">
				{m.settings_developer_token_revoked({ date: formatDateTime(token.revokedAt) })}
				{#if token.revocationReason}
					· {describeRevocationReason(token.revocationReason)}
				{/if}
			</p>
		{/if}
	</div>
	{#if token.state === 'active'}
		<Button variant="quiet" class="revoke" onclick={onrevoke}>
			{m.settings_developer_token_revoke()}<span class="visually-hidden">
				{m.settings_developer_token_revoke_context({ name: token.name })}
			</span>
		</Button>
	{/if}
</li>

<style>
	.token {
		display: grid;
		grid-template-columns: minmax(0, 1fr) auto;
		gap: var(--space-3);
		align-items: center;
		padding-block: var(--space-2);
		border-block-start: var(--border-width-thin) solid var(--color-border);
	}

	.text {
		display: grid;
		gap: var(--space-1);
		padding-block: var(--space-1);
	}

	.name {
		display: flex;
		flex-wrap: wrap;
		align-items: baseline;
		gap: var(--space-1) var(--space-3);
		font-weight: var(--font-weight-medium);
		overflow-wrap: anywhere;
	}

	.muted {
		color: var(--color-text-muted);
		font-size: var(--font-size-meta);
		overflow-wrap: anywhere;
	}

	.token :global(.revoke) {
		min-block-size: var(--size-control-sm);
		margin-inline-end: calc(-1 * var(--space-2));
		padding-inline: var(--space-2);
		color: var(--color-accent);
		font-size: var(--font-size-sm);
		font-weight: var(--font-weight-regular);
	}

	.token :global(.revoke:hover) {
		background-color: transparent;
		text-decoration: underline;
	}
</style>
