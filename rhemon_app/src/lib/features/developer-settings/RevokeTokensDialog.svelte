<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import Button from '#lib/components/ui/Button.svelte';
	import Dialog from '#lib/components/ui/Dialog.svelte';
	import { isFailureCode } from '#lib/features/account-settings/failures.ts';
	import FormAlert from '#lib/features/auth/FormAlert.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { revokeAllBotTokens, revokeBotToken, type BotToken } from './api.ts';
	import { describeBotFailure } from './failures.ts';

	interface Props {
		botId: string;
		token: BotToken | null;
		activeCount: number;
		onrevoked: (message: string) => void;
		onclose: () => void;
	}

	let { botId, token, activeCount, onrevoked, onclose }: Props = $props();

	let failure = $state<string | null>(null);
	let revoking = $state(false);

	async function revoke() {
		if (revoking) return;
		failure = null;
		revoking = true;
		if (token) {
			const result = await revokeBotToken(botId, token.id);
			revoking = false;
			if (result.ok || isFailureCode(result.failure, 'not_found')) {
				onrevoked(m.settings_developer_token_revoked_status({ name: token.name }));
			} else {
				failure = describeBotFailure(result.failure);
			}
			return;
		}
		const result = await revokeAllBotTokens(botId);
		revoking = false;
		if (result.ok) onrevoked(m.settings_developer_tokens_revoked_status({ count: result.value }));
		else failure = describeBotFailure(result.failure);
	}
</script>

<Dialog
	title={token
		? m.settings_developer_token_revoke_title({ name: token.name })
		: m.settings_developer_tokens_revoke_all_title()}
	description={token
		? m.settings_developer_token_revoke_text()
		: m.settings_developer_tokens_revoke_all_text({ count: activeCount })}
	busy={revoking}
	{onclose}
>
	{#snippet children(close)}
		<div class="content">
			{#if failure}
				<FormAlert title={m.settings_developer_revoke_failed()} message={failure} />
			{/if}
			<div class="actions">
				<Button disabled={revoking} onclick={close}>{m.settings_developer_cancel()}</Button>
				<Button variant="primary" pending={revoking} onclick={() => void revoke()}>
					{token ? m.settings_developer_token_revoke() : m.settings_developer_tokens_revoke_all()}
				</Button>
			</div>
		</div>
	{/snippet}
</Dialog>

<style>
	.content {
		display: grid;
		gap: var(--space-4);
	}

	.actions {
		display: flex;
		flex-wrap: wrap;
		justify-content: flex-end;
		gap: var(--space-2);
	}
</style>
