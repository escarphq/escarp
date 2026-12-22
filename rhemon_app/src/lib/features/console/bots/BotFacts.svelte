<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import ProfileLink from '#lib/features/profiles/ProfileLink.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { formatRecordTime } from '../audit/format.ts';
	import { readBotSourceLink, type Bot } from './api.ts';

	interface Props {
		bot: Bot;
	}

	let { bot }: Props = $props();

	const SOURCE_RELATIONS = 'nofollow ugc noopener noreferrer';
	const sourceUrl = $derived(readBotSourceLink(bot.sourceUrl));
</script>

<div class="facts">
	<p class="description" dir="auto">{bot.description}</p>
	<dl>
		<div>
			<dt>{m.console_bots_owner()}</dt>
			<dd><ProfileLink username={bot.owner.username} /></dd>
		</div>
		<div>
			<dt>{m.console_bots_created()}</dt>
			<dd>{formatRecordTime(bot.createdAt)}</dd>
		</div>
		<div>
			<dt>{m.console_bots_tokens()}</dt>
			<dd>{bot.activeTokens}</dd>
		</div>
		<div>
			<dt>{m.console_bots_last_used()}</dt>
			<dd>{bot.lastUsedAt ? formatRecordTime(bot.lastUsedAt) : m.console_bots_never()}</dd>
		</div>
		<div>
			<dt>{m.console_bots_rules()}</dt>
			<dd>{bot.rulesVersion}</dd>
		</div>
		{#if bot.sourceUrl}
			<div>
				<dt>{m.console_bots_source()}</dt>
				<dd>
					{#if sourceUrl}
						<!-- eslint-disable-next-line svelte/no-navigation-without-resolve -->
						<a href={sourceUrl} rel={SOURCE_RELATIONS}>{sourceUrl}</a>
					{:else}
						{bot.sourceUrl}
					{/if}
				</dd>
			</div>
		{/if}
		{#if bot.pausedAt}
			<div>
				<dt>{m.console_bots_paused_at()}</dt>
				<dd>{formatRecordTime(bot.pausedAt)}</dd>
			</div>
		{/if}
		{#if bot.retiredAt}
			<div>
				<dt>{m.console_bots_retired_at()}</dt>
				<dd>{formatRecordTime(bot.retiredAt)}</dd>
			</div>
		{/if}
	</dl>
	{#if bot.disabled}
		<dl class="disabled" aria-label={m.console_bots_disabled_details()}>
			<div>
				<dt>{m.console_bots_disabled_at()}</dt>
				<dd>{formatRecordTime(bot.disabled.disabledAt)}</dd>
			</div>
			<div>
				<dt>{m.console_bots_disabled_by()}</dt>
				<dd>
					{#if bot.disabled.disabledBy}
						<ProfileLink username={bot.disabled.disabledBy.username} />
					{:else}
						{m.console_bots_unknown_account()}
					{/if}
				</dd>
			</div>
			<div>
				<dt>{m.console_bots_disabled_reason()}</dt>
				<dd class="text" dir="auto">{bot.disabled.reason}</dd>
			</div>
		</dl>
	{/if}
</div>

<style>
	.facts {
		display: grid;
		gap: var(--space-4);
		overflow-wrap: anywhere;
	}

	.description,
	.text {
		max-inline-size: var(--measure-reading);
		white-space: pre-line;
	}

	dl {
		display: grid;
		gap: var(--space-1);
		margin: 0;
		font-size: var(--font-size-sm);
	}

	dl > div {
		display: flex;
		flex-wrap: wrap;
		gap: 0 var(--space-3);
	}

	dt {
		min-inline-size: var(--size-settings-label);
		color: var(--color-text-muted);
	}

	dd {
		min-inline-size: 0;
		margin: 0;
	}

	.disabled {
		padding: var(--space-3);
		border-inline-start: var(--border-width-thick) solid var(--color-warning);
	}
</style>
