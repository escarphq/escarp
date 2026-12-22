<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import Button from '#lib/components/ui/Button.svelte';
	import ProfileLink from '#lib/features/profiles/ProfileLink.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { formatRecordTime } from '../audit/format.ts';
	import PanelSection from '../PanelSection.svelte';
	import type { BotAction, BotActionAvailability } from './actions.ts';
	import type { Bot } from './api.ts';
	import { describeCapability } from './labels.ts';

	interface Props {
		bot: Bot;
		available: BotActionAvailability;
		onaction: (action: BotAction) => void;
	}

	let { bot, available, onaction }: Props = $props();
</script>

<PanelSection
	title={m.console_bots_capabilities()}
	description={m.console_bots_capabilities_text()}
>
	{#if bot.capabilities.length === 0}
		<p class="note">{m.console_bots_capabilities_none()}</p>
	{:else}
		<ul aria-label={m.console_bots_capabilities()}>
			{#each bot.capabilities as grant (grant.capability)}
				<li>
					<div class="line">
						<strong>{describeCapability(grant.capability)}</strong>
						{#if available.revoke}
							<Button
								aria-label={m.console_bots_revoke_capability({
									capability: describeCapability(grant.capability)
								})}
								onclick={() => onaction({ kind: 'revoke', capability: grant.capability })}
							>
								{m.console_bots_revoke()}
							</Button>
						{/if}
					</div>
					<p class="meta">
						{m.console_bots_granted_at({ time: formatRecordTime(grant.grantedAt) })}
						·
						{#if grant.grantedBy}
							<ProfileLink username={grant.grantedBy.username} />
						{:else}
							{m.console_bots_unknown_account()}
						{/if}
					</p>
					{#if grant.note}
						<p class="text" dir="auto">{grant.note}</p>
					{/if}
				</li>
			{/each}
		</ul>
	{/if}
	{#if available.grantable.length > 0}
		<div class="actions">
			{#each available.grantable as capability (capability)}
				<Button onclick={() => onaction({ kind: 'grant', capability })}>
					{m.console_bots_grant_capability({ capability: describeCapability(capability) })}
				</Button>
			{/each}
		</div>
	{/if}
</PanelSection>

{#if bot.endedCapabilities.length > 0}
	<PanelSection title={m.console_bots_ended()} description={m.console_bots_ended_text()}>
		<ul aria-label={m.console_bots_ended()}>
			{#each bot.endedCapabilities as grant (grant.capability)}
				<li>
					<strong>{describeCapability(grant.capability)}</strong>
					<p class="meta">
						{m.console_bots_granted_at({ time: formatRecordTime(grant.grantedAt) })}
					</p>
					<p class="meta">
						{m.console_bots_ended_at({ time: formatRecordTime(grant.endedAt) })}
						·
						{#if grant.endedBy}
							<ProfileLink username={grant.endedBy.username} />
						{:else}
							{m.console_bots_unknown_account()}
						{/if}
					</p>
					{#if grant.note}
						<p class="text" dir="auto">{grant.note}</p>
					{/if}
				</li>
			{/each}
		</ul>
	</PanelSection>
{/if}

<PanelSection title={m.console_bots_requests()} description={m.console_bots_requests_text()}>
	{#if bot.openRequests.length === 0}
		<p class="note">{m.console_bots_requests_none()}</p>
	{:else}
		<ul aria-label={m.console_bots_requests()}>
			{#each bot.openRequests as request (request.id)}
				<li>
					<div class="line">
						<strong>{describeCapability(request.capability)}</strong>
						<span class="actions">
							{#if available.grantRequests}
								<Button
									aria-label={m.console_bots_grant_capability({
										capability: describeCapability(request.capability)
									})}
									onclick={() => onaction({ kind: 'grant', capability: request.capability })}
								>
									{m.console_bots_grant()}
								</Button>
							{/if}
							{#if available.decline}
								<Button
									aria-label={m.console_bots_decline_capability({
										capability: describeCapability(request.capability)
									})}
									onclick={() => onaction({ kind: 'decline', request })}
								>
									{m.console_bots_decline()}
								</Button>
							{/if}
						</span>
					</div>
					<p class="meta">
						{m.console_bots_requested_at({ time: formatRecordTime(request.requestedAt) })}
					</p>
					<p class="text" dir="auto">{request.reason}</p>
				</li>
			{/each}
		</ul>
	{/if}
</PanelSection>

<style>
	ul {
		display: grid;
		margin: 0;
		padding: 0;
		border-block-start: var(--border-width-thin) solid var(--color-border);
		list-style: none;
	}

	li {
		display: grid;
		gap: var(--space-1);
		padding-block: var(--space-3);
		overflow-wrap: anywhere;
	}

	li + li {
		border-block-start: var(--border-width-thin) solid var(--color-border);
	}

	.line,
	.actions {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		justify-content: space-between;
		gap: var(--space-2) var(--space-3);
	}

	.actions {
		justify-content: flex-start;
	}

	.meta,
	.note {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	.text {
		max-inline-size: var(--measure-reading);
		white-space: pre-line;
	}
</style>
