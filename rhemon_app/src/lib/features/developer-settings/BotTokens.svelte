<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { onMount, tick } from 'svelte';
	import type { ApiOutcome } from '#lib/api/client.ts';
	import Button from '#lib/components/ui/Button.svelte';
	import LoadFailure from '#lib/features/account-settings/LoadFailure.svelte';
	import SettingsPanel from '#lib/features/account-settings/SettingsPanel.svelte';
	import StatusMessage from '#lib/features/account-settings/StatusMessage.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { loadBotTokens, type Bot, type BotToken } from './api.ts';
	import BotTokenEntry from './BotTokenEntry.svelte';
	import CreateTokenDialog from './CreateTokenDialog.svelte';
	import { describeBotFailure } from './failures.ts';
	import RevokeTokensDialog from './RevokeTokensDialog.svelte';

	interface Props {
		bot: Bot;
		reload: () => Promise<ApiOutcome<Bot>>;
	}

	let { bot, reload }: Props = $props();

	let tokens = $state.raw<BotToken[] | null>(null);
	let loadError = $state<string | null>(null);
	let creating = $state(false);
	let revoking = $state<{ token: BotToken | null } | null>(null);
	let announcement = $state<string | null>(null);
	let heading = $state<HTMLHeadingElement>();

	const activeTokens = $derived(tokens?.filter((token) => token.state === 'active') ?? []);
	const canCreate = $derived(bot.state === 'active' || bot.state === 'paused');

	onMount(() => {
		void load();
	});

	async function load() {
		loadError = null;
		const result = await loadBotTokens(bot.id);
		if (result.ok) tokens = result.value;
		else loadError = describeBotFailure(result.failure);
	}

	function addToken(token: BotToken) {
		tokens = [token, ...(tokens ?? [])];
		announcement = m.settings_developer_token_created_status({ name: token.name });
	}

	async function finishRevocation(message: string) {
		revoking = null;
		announcement = message;
		await tick();
		heading?.focus();
		await load();
	}

	function startRevocation(token: BotToken | null) {
		announcement = null;
		revoking = { token };
	}
</script>

<SettingsPanel
	title={m.settings_developer_tokens_title()}
	description={m.settings_developer_tokens_text()}
	bind:heading
>
	<StatusMessage message={announcement} />
	{#if canCreate}
		<div>
			<Button
				variant="primary"
				onclick={() => {
					announcement = null;
					creating = true;
				}}
			>
				{m.settings_developer_token_create()}
			</Button>
		</div>
	{:else if bot.state === 'disabled'}
		<p class="muted">{m.settings_developer_tokens_disabled()}</p>
	{/if}

	{#if loadError}
		<LoadFailure
			title={m.settings_developer_tokens_load_failed()}
			message={loadError}
			onretry={load}
		/>
	{:else if tokens === null}
		<p class="muted" role="status">{m.settings_developer_tokens_loading()}</p>
	{:else if tokens.length === 0}
		<p class="muted">{m.settings_developer_tokens_empty()}</p>
	{:else}
		<ul class="tokens" aria-label={m.settings_developer_tokens_title()}>
			{#each tokens as token (token.id)}
				<BotTokenEntry {token} onrevoke={() => startRevocation(token)} />
			{/each}
		</ul>
		{#if activeTokens.length > 0}
			<div>
				<Button onclick={() => startRevocation(null)}>
					{m.settings_developer_tokens_revoke_all()}
				</Button>
			</div>
		{/if}
	{/if}
</SettingsPanel>

{#if creating}
	<CreateTokenDialog
		{bot}
		oncreated={addToken}
		onclose={() => (creating = false)}
		onoutdated={() => void reload()}
	/>
{/if}

{#if revoking}
	<RevokeTokensDialog
		botId={bot.id}
		token={revoking.token}
		activeCount={activeTokens.length}
		onrevoked={finishRevocation}
		onclose={() => (revoking = null)}
	/>
{/if}

<style>
	.muted {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	.tokens {
		display: grid;
		margin: 0;
		padding: 0;
		list-style: none;
	}
</style>
