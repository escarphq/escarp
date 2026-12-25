<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { onMount } from 'svelte';
	import { resolve } from '$app/paths';
	import type { ApiOutcome } from '#lib/api/client.ts';
	import Notice from '#lib/components/ui/Notice.svelte';
	import LoadFailure from '#lib/features/account-settings/LoadFailure.svelte';
	import { isFailureCode } from '#lib/features/account-settings/failures.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { isUsable, loadBot, type Bot } from './api.ts';
	import BotCapabilities from './BotCapabilities.svelte';
	import BotDescriptionForm from './BotDescriptionForm.svelte';
	import BotStatus from './BotStatus.svelte';
	import BotTokens from './BotTokens.svelte';
	import { describeBotFailure } from './failures.ts';

	interface Props {
		botId: string;
	}

	let { botId }: Props = $props();

	let bot = $state.raw<Bot | null>(null);
	let loadError = $state<string | null>(null);
	let missing = $state(false);

	onMount(() => {
		void load();
	});

	async function load() {
		loadError = null;
		const result = await reload();
		if (!result.ok && !missing) loadError = describeBotFailure(result.failure);
	}

	async function reload(): Promise<ApiOutcome<Bot>> {
		const result = await loadBot(botId);
		if (result.ok) bot = result.value;
		else if (isFailureCode(result.failure, 'not_found')) missing = true;
		return result;
	}

	function replace(next: Bot) {
		bot = next;
	}
</script>

<div class="bot-page">
	<p class="back">
		<a href={resolve('/settings/developer')}>{m.settings_developer_back()}</a>
	</p>
	{#if missing}
		<Notice title={m.settings_developer_bot_missing_title()}>
			{m.settings_developer_bot_missing()}
		</Notice>
	{:else if loadError}
		<LoadFailure
			title={m.settings_developer_bot_load_failed()}
			message={loadError}
			onretry={load}
		/>
	{:else if bot === null}
		<p class="muted" role="status">{m.settings_developer_bot_loading()}</p>
	{:else}
		{#if isUsable(bot) && !bot.rulesAccepted}
			<Notice title={m.settings_developer_rules_pending_title()}>
				{m.settings_developer_rules_pending()}
			</Notice>
		{/if}
		<BotStatus {bot} onchange={replace} {reload} />
		<BotDescriptionForm {bot} onchange={replace} {reload} />
		<BotCapabilities {bot} {reload} />
		{#key bot.state === 'retired'}
			<BotTokens {bot} {reload} />
		{/key}
	{/if}
</div>

<style>
	.bot-page {
		display: grid;
		gap: var(--space-8);
	}

	.back {
		font-size: var(--font-size-sm);
	}

	.muted {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}
</style>
