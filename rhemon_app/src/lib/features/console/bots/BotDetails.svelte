<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { onMount, tick } from 'svelte';
	import { resolve } from '$app/paths';
	import type { ApiFailure } from '#lib/api/client.ts';
	import Button from '#lib/components/ui/Button.svelte';
	import Notice from '#lib/components/ui/Notice.svelte';
	import LoadFailure from '#lib/features/account-settings/LoadFailure.svelte';
	import StatusMessage from '#lib/features/account-settings/StatusMessage.svelte';
	import { getAccountSession } from '#lib/features/auth/account-session.svelte.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { NOT_FOUND_STATUS } from '../action-outcome.ts';
	import ConsolePanel from '../ConsolePanel.svelte';
	import PanelSection from '../PanelSection.svelte';
	import StateMark from '../StateMark.svelte';
	import { describeBotActionDone, isOwnBot, listBotActions, type BotAction } from './actions.ts';
	import BotActionDialog from './BotActionDialog.svelte';
	import { loadBot, type Bot } from './api.ts';
	import BotCapabilities from './BotCapabilities.svelte';
	import BotDecisions from './BotDecisions.svelte';
	import BotFacts from './BotFacts.svelte';
	import { describeBotFailure } from './failures.ts';
	import { describeBotState } from './labels.ts';

	interface Props {
		botId: string;
	}

	let { botId }: Props = $props();

	const session = getAccountSession();

	let bot = $state.raw<Bot | null>(null);
	let failure = $state.raw<ApiFailure | null>(null);
	let missing = $state(false);
	let pending = $state.raw<BotAction | null>(null);
	let announcement = $state<string | null>(null);
	let heading = $state<HTMLHeadingElement>();

	const own = $derived(bot !== null && isOwnBot(bot, session.account?.id));
	const available = $derived(bot && listBotActions(bot, session.account?.id));

	onMount(() => void load());

	async function load() {
		failure = null;
		const result = await loadBot(botId);
		if (result.ok) {
			bot = result.value;
			missing = false;
		} else if (result.failure.kind === 'error' && result.failure.status === NOT_FOUND_STATUS) {
			bot = null;
			missing = true;
		} else {
			failure = result.failure;
		}
	}

	function start(action: BotAction) {
		announcement = null;
		pending = action;
	}

	async function finish(action: BotAction, current: Bot, changed: Bot | null) {
		pending = null;
		announcement = describeBotActionDone(action, current);
		if (changed) bot = changed;
		await tick();
		heading?.focus();
		if (!changed) await load();
	}
</script>

<ConsolePanel
	title={bot?.username ?? m.console_bots_title()}
	description={bot ? m.console_bots_owned_by({ username: bot.owner.username }) : undefined}
	bind:heading
>
	<p class="links">
		<a href={resolve('/console/bots')}>{m.console_bots_back()}</a>
		{#if bot}
			<a href={resolve('/@[username]', { username: bot.username })}>
				{m.console_accounts_profile()}
			</a>
		{/if}
	</p>
	<StatusMessage message={announcement} />
	{#if failure}
		<LoadFailure
			title={m.console_bots_load_failed()}
			message={describeBotFailure(failure)}
			onretry={() => void load()}
		/>
	{/if}
	{#if bot && available}
		{@const current = bot}
		<ul class="marks" aria-label={m.console_bots_marks()}>
			<li>
				<StateMark
					label={describeBotState(current.state)}
					emphasized={current.state === 'disabled' || current.state === 'retired'}
				/>
			</li>
			{#if current.openRequests.length > 0}
				<li>
					<StateMark
						label={m.console_bots_open_requests({ count: current.openRequests.length })}
						emphasized
					/>
				</li>
			{/if}
		</ul>
		{#if own}
			<Notice title={m.console_bots_own_title()}>{m.console_bots_own_text()}</Notice>
		{/if}
		{#if current.state !== 'retired' && !current.rulesAccepted}
			<Notice title={m.console_bots_rules_pending_title()}>
				{m.console_bots_rules_pending()}
			</Notice>
		{/if}
		<BotFacts bot={current} />
		<BotCapabilities bot={current} {available} onaction={start} />
		<BotDecisions decisions={current.lastDecisions} />
		<PanelSection title={m.console_bots_state_title()} description={m.console_bots_state_text()}>
			{#if current.state === 'retired'}
				<p class="note">{m.console_bots_retired_note()}</p>
			{:else}
				<div class="actions">
					{#if available.disable}
						<Button onclick={() => start({ kind: 'disable' })}>{m.console_bots_disable()}</Button>
					{/if}
					{#if available.enable}
						<Button onclick={() => start({ kind: 'enable' })}>{m.console_bots_enable()}</Button>
					{/if}
					{#if available.revokeTokens}
						<Button onclick={() => start({ kind: 'revoke_tokens' })}>
							{m.console_bots_tokens_revoke()}
						</Button>
					{/if}
					{#if available.retire}
						<Button onclick={() => start({ kind: 'retire' })}>{m.console_bots_retire()}</Button>
					{/if}
				</div>
			{/if}
		</PanelSection>
	{:else if missing}
		<p class="note" role="status">{m.console_bots_missing()}</p>
	{:else if !failure}
		<p class="note" role="status">{m.console_list_loading()}</p>
	{/if}
</ConsolePanel>

{#if pending && bot}
	{@const action = pending}
	{@const current = bot}
	<BotActionDialog
		{action}
		bot={current}
		ondone={(changed: Bot | null) => void finish(action, current, changed)}
		onstale={() => void load()}
		onclose={() => (pending = null)}
	/>
{/if}

<style>
	.links {
		display: flex;
		flex-wrap: wrap;
		gap: var(--space-2) var(--space-5);
		font-size: var(--font-size-sm);
	}

	.marks,
	.actions {
		display: flex;
		flex-wrap: wrap;
		gap: var(--space-2);
		margin: 0;
		padding: 0;
		list-style: none;
	}

	.note {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}
</style>
