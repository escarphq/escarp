<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { tick } from 'svelte';
	import type { ApiOutcome } from '#lib/api/client.ts';
	import Button from '#lib/components/ui/Button.svelte';
	import Notice from '#lib/components/ui/Notice.svelte';
	import SettingsPanel from '#lib/features/account-settings/SettingsPanel.svelte';
	import StatusMessage from '#lib/features/account-settings/StatusMessage.svelte';
	import { formatDate, formatDateTime } from '#lib/features/account-settings/format.ts';
	import FormAlert from '#lib/features/auth/FormAlert.svelte';
	import StateMark from '#lib/features/console/StateMark.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { pauseBot, resumeBot, type Bot } from './api.ts';
	import { describeBotFailure, isOutdatedBotFailure } from './failures.ts';
	import { describeBotState } from './labels.ts';
	import RetireBotDialog from './RetireBotDialog.svelte';

	interface Props {
		bot: Bot;
		onchange: (bot: Bot) => void;
		reload: () => Promise<ApiOutcome<Bot>>;
	}

	let { bot, onchange, reload }: Props = $props();

	let changing = $state(false);
	let retiring = $state(false);
	let failure = $state<string | null>(null);
	let announcement = $state<string | null>(null);
	let heading = $state<HTMLHeadingElement>();

	const retired = $derived(bot.state === 'retired');

	async function togglePause() {
		if (changing) return;
		changing = true;
		failure = null;
		announcement = null;
		const paused = bot.pausedAt !== null;
		const result = paused ? await resumeBot(bot.id) : await pauseBot(bot.id);
		changing = false;
		if (!result.ok) {
			failure = describeBotFailure(result.failure);
			if (isOutdatedBotFailure(result.failure)) await reload();
			return;
		}
		onchange(result.value);
		announcement = paused ? m.settings_developer_resumed() : m.settings_developer_paused();
	}

	async function finishRetirement(next: Bot) {
		retiring = false;
		onchange(next);
		failure = null;
		announcement = m.settings_developer_retired();
		await tick();
		heading?.focus();
	}
</script>

<SettingsPanel title={`@${bot.username}`} bind:heading>
	<dl class="facts">
		<div class="row">
			<dt>{m.settings_developer_state()}</dt>
			<dd>
				<StateMark label={describeBotState(bot.state)} emphasized={bot.state === 'disabled'} />
			</dd>
		</div>
		<div class="row">
			<dt>{m.settings_developer_created_label()}</dt>
			<dd><time datetime={bot.createdAt}>{formatDate(bot.createdAt)}</time></dd>
		</div>
		<div class="row">
			<dt>{m.settings_developer_last_used()}</dt>
			<dd>
				{#if bot.lastUsedAt}
					<time datetime={bot.lastUsedAt}>{formatDateTime(bot.lastUsedAt)}</time>
				{:else}
					{m.settings_developer_never_used()}
				{/if}
			</dd>
		</div>
	</dl>

	{#if bot.retiredAt}
		<Notice title={m.settings_developer_retired_title({ date: formatDate(bot.retiredAt) })}>
			{m.settings_developer_retired_text()}
		</Notice>
	{:else if bot.disabled}
		<Notice
			tone="danger"
			title={m.settings_developer_disabled_title({ date: formatDateTime(bot.disabled.disabledAt) })}
		>
			<p class="reason" dir="auto">
				{m.settings_developer_disabled_reason({ reason: bot.disabled.reason })}
			</p>
			<p>{m.settings_developer_disabled_text()}</p>
		</Notice>
	{/if}
	{#if !retired && bot.pausedAt}
		<Notice title={m.settings_developer_paused_title({ date: formatDateTime(bot.pausedAt) })}>
			{m.settings_developer_paused_text()}
		</Notice>
	{/if}

	{#if failure}
		<FormAlert title={m.settings_developer_change_failed()} message={failure} />
	{/if}
	<StatusMessage message={announcement} />

	{#if !retired}
		<div class="actions">
			<Button pending={changing} onclick={togglePause}>
				{bot.pausedAt ? m.settings_developer_resume() : m.settings_developer_pause()}
			</Button>
			<Button variant="quiet" onclick={() => (retiring = true)}>
				{m.settings_developer_retire()}
			</Button>
		</div>
		{#if !bot.pausedAt}
			<p class="muted">{m.settings_developer_pause_hint()}</p>
		{/if}
	{/if}
</SettingsPanel>

{#if retiring}
	<RetireBotDialog
		{bot}
		onretired={(next: Bot) => void finishRetirement(next)}
		onclose={() => (retiring = false)}
		onoutdated={() => void reload()}
	/>
{/if}

<style>
	.facts {
		display: grid;
		gap: var(--space-2);
		margin: 0;
	}

	.row {
		display: grid;
		grid-template-columns: minmax(8rem, auto) 1fr;
		gap: var(--space-3);
		align-items: baseline;
	}

	dt {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	dd {
		margin: 0;
	}

	.reason {
		overflow-wrap: anywhere;
		white-space: pre-line;
	}

	.actions {
		display: flex;
		flex-wrap: wrap;
		gap: var(--space-2);
	}

	.muted {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}
</style>
