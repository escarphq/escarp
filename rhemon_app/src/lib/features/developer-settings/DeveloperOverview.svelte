<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { onMount } from 'svelte';
	import { resolve } from '$app/paths';
	import Notice from '#lib/components/ui/Notice.svelte';
	import LoadFailure from '#lib/features/account-settings/LoadFailure.svelte';
	import SettingsPanel from '#lib/features/account-settings/SettingsPanel.svelte';
	import { formatDate } from '#lib/features/account-settings/format.ts';
	import StateMark from '#lib/features/console/StateMark.svelte';
	import InlineMessage from '#lib/i18n/InlineMessage.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { loadOwnBots, type OwnBots } from './api.ts';
	import { describeBotFailure } from './failures.ts';
	import { describeBotState } from './labels.ts';

	let ownBots = $state.raw<OwnBots | null>(null);
	const bots = $derived(ownBots?.bots ?? null);
	let loadError = $state<string | null>(null);

	onMount(() => {
		void load();
	});

	async function load() {
		loadError = null;
		const result = await loadOwnBots();
		if (result.ok) ownBots = result.value;
		else loadError = describeBotFailure(result.failure);
	}
</script>

<div class="developer">
	<SettingsPanel
		title={m.settings_developer_title()}
		description={m.settings_developer_description()}
	>
		{#if ownBots?.currentRulesVersion === null}
			<Notice title={m.settings_developer_rules_unavailable_title()}>
				{m.settings_developer_rules_unavailable()}
			</Notice>
		{:else if ownBots}
			<div>
				<a class="create" href={resolve('/settings/developer/new')}>
					{m.settings_developer_create()}
				</a>
			</div>
		{/if}
		{#if loadError}
			<LoadFailure title={m.settings_developer_load_failed()} message={loadError} onretry={load} />
		{:else if bots === null}
			<p class="muted" role="status">{m.settings_developer_loading()}</p>
		{:else if bots.length === 0}
			<p class="muted">{m.settings_developer_empty()}</p>
		{:else}
			<ul class="bots" aria-label={m.settings_developer_list_label()}>
				{#each bots as bot (bot.id)}
					<li class="bot">
						<p class="name">
							<a href={resolve('/settings/developer/[bot]', { bot: bot.id })}>{bot.username}</a>
							<StateMark
								label={describeBotState(bot.state)}
								emphasized={bot.state === 'disabled'}
							/>
						</p>
						<p class="description" dir="auto">{bot.description}</p>
						<p class="muted">
							<InlineMessage message={(date: string) => m.settings_developer_created({ date })}>
								<time datetime={bot.createdAt}>{formatDate(bot.createdAt)}</time>
							</InlineMessage>
							·
							{m.settings_developer_active_tokens({ count: bot.activeTokens })}
						</p>
					</li>
				{/each}
			</ul>
		{/if}
	</SettingsPanel>

	<SettingsPanel title={m.settings_developer_documentation_title()}>
		<p class="muted">{m.settings_developer_documentation_unavailable()}</p>
	</SettingsPanel>
</div>

<style>
	.developer {
		display: grid;
		gap: var(--space-8);
	}

	.muted {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	.create {
		display: inline-flex;
		align-items: center;
		min-block-size: var(--size-control);
		padding-inline: var(--space-4);
		border-radius: var(--radius-md);
		background-color: var(--color-action);
		color: var(--color-on-action);
		font-weight: var(--font-weight-medium);
		text-decoration: none;
	}

	.create:hover {
		background-color: var(--color-action-hover);
	}

	.bots {
		display: grid;
		margin: 0;
		padding: 0;
		list-style: none;
	}

	.bot {
		display: grid;
		gap: var(--space-1);
		padding-block: var(--space-3);
		border-block-start: var(--border-width-thin) solid var(--color-border);
	}

	.name {
		display: flex;
		flex-wrap: wrap;
		align-items: baseline;
		gap: var(--space-1) var(--space-3);
		font-weight: var(--font-weight-medium);
		overflow-wrap: anywhere;
	}

	.description {
		overflow-wrap: anywhere;
		white-space: pre-line;
	}

	.bot .muted {
		font-size: var(--font-size-meta);
	}

	@media (forced-colors: active) {
		.create {
			border: var(--border-width-thin) solid LinkText;
		}
	}
</style>
