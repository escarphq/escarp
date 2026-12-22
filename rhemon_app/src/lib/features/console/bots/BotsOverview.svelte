<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { onMount } from 'svelte';
	import Button from '#lib/components/ui/Button.svelte';
	import SelectField from '#lib/components/ui/SelectField.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import ConsolePanel from '../ConsolePanel.svelte';
	import CursorListView from '../CursorListView.svelte';
	import { FilteredList } from '../filtered-list.svelte.ts';
	import { BOT_STATES, loadBots, type Bot, type BotFilter, type BotState } from './api.ts';
	import BotEntry from './BotEntry.svelte';
	import { describeBotState } from './labels.ts';

	const ANY = '';
	const OPEN = 'open';

	const bots = new FilteredList<Bot, BotFilter>(
		{ state: null, openRequests: false, owner: null },
		loadBots
	);

	let stateFilter = $state<BotState | typeof ANY>(ANY);
	let requests = $state<typeof OPEN | typeof ANY>(ANY);

	onMount(() => void bots.list.reload());
</script>

<ConsolePanel title={m.console_bots_title()} description={m.console_bots_description()}>
	<div class="filters">
		<SelectField
			label={m.console_bots_filter_state()}
			options={[
				{ value: ANY, label: m.console_filter_any() },
				...BOT_STATES.map((value) => ({ value, label: describeBotState(value) }))
			]}
			bind:value={stateFilter}
			onchange={() => bots.apply({ state: stateFilter || null })}
		/>
		<SelectField
			label={m.console_bots_filter_requests()}
			options={[
				{ value: ANY, label: m.console_filter_any() },
				{ value: OPEN, label: m.console_bots_filter_requests_open() }
			]}
			bind:value={requests}
			onchange={() => bots.apply({ openRequests: requests === OPEN })}
		/>
	</div>
	{#if bots.filter.owner}
		<p class="owner">
			<span>{m.console_bots_filter_owner({ username: bots.filter.owner.username })}</span>
			<Button variant="quiet" onclick={() => bots.apply({ owner: null })}>
				{m.console_bots_filter_owner_clear()}
			</Button>
		</p>
	{/if}
	<CursorListView
		list={bots.list}
		label={m.console_bots_list()}
		failureTitle={m.console_bots_list_failed()}
		empty={bots.filtered ? m.console_bots_none_filtered() : m.console_bots_none()}
	>
		{#snippet entry(bot: Bot)}
			<BotEntry {bot} onowner={() => bots.apply({ owner: bot.owner })} />
		{/snippet}
	</CursorListView>
</ConsolePanel>

<style>
	.filters {
		display: flex;
		flex-wrap: wrap;
		align-items: flex-start;
		gap: var(--space-3) var(--space-4);
	}

	.filters > :global(*) {
		flex: 0 1 var(--size-drawer);
		min-inline-size: 0;
	}

	.owner {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: var(--space-2);
		overflow-wrap: anywhere;
	}
</style>
