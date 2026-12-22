<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import Button from '#lib/components/ui/Button.svelte';
	import ProfileLink from '#lib/features/profiles/ProfileLink.svelte';
	import { localizedListFormat } from '#lib/i18n/formatting.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { formatRecordTime } from '../audit/format.ts';
	import StateMark from '../StateMark.svelte';
	import type { Bot } from './api.ts';
	import { describeBotState, describeCapability } from './labels.ts';

	interface Props {
		bot: Bot;
		onowner: () => void;
	}

	let { bot, onowner }: Props = $props();

	const listFormat = localizedListFormat({ type: 'conjunction' });

	const capabilities = $derived(
		bot.capabilities.length === 0
			? m.console_bots_capabilities_none()
			: listFormat().format(
					bot.capabilities.map(({ capability }) => describeCapability(capability))
				)
	);
</script>

<div class="bot">
	<div class="line">
		<a href={resolve('/console/bots/[bot]', { bot: bot.id })}>{bot.username}</a>
		<StateMark
			label={describeBotState(bot.state)}
			emphasized={bot.state === 'disabled' || bot.state === 'retired'}
		/>
		{#if bot.openRequests.length > 0}
			<StateMark
				label={m.console_bots_open_requests({ count: bot.openRequests.length })}
				emphasized
			/>
		{/if}
	</div>
	<dl>
		<div>
			<dt>{m.console_bots_owner()}</dt>
			<dd><ProfileLink username={bot.owner.username} /></dd>
		</div>
		<div>
			<dt>{m.console_bots_capabilities()}</dt>
			<dd>{capabilities}</dd>
		</div>
		<div>
			<dt>{m.console_bots_created()}</dt>
			<dd>{formatRecordTime(bot.createdAt)}</dd>
		</div>
	</dl>
	<div>
		<Button variant="quiet" onclick={onowner}>
			{m.console_bots_by_owner({ username: bot.owner.username })}
		</Button>
	</div>
</div>

<style>
	.bot {
		display: grid;
		gap: var(--space-2);
		overflow-wrap: anywhere;
	}

	.line {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: var(--space-2) var(--space-3);
	}

	a {
		font-weight: var(--font-weight-medium);
	}

	dl {
		display: flex;
		flex-wrap: wrap;
		gap: var(--space-1) var(--space-5);
		margin: 0;
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	dl > div {
		display: flex;
		gap: var(--space-1);
	}

	dt::after {
		content: ':';
	}

	dd {
		margin: 0;
	}
</style>
