<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { ApiOutcome } from '#lib/api/client.ts';
	import Button from '#lib/components/ui/Button.svelte';
	import SettingsPanel from '#lib/features/account-settings/SettingsPanel.svelte';
	import StatusMessage from '#lib/features/account-settings/StatusMessage.svelte';
	import { formatDate } from '#lib/features/account-settings/format.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { acceptsNewAccess, BOT_CAPABILITIES, type Bot, type BotCapability } from './api.ts';
	import CapabilityRequestForm from './CapabilityRequestForm.svelte';
	import { describeCapability, describeCapabilityPurpose, describeDecision } from './labels.ts';

	interface Props {
		bot: Bot;
		reload: () => Promise<ApiOutcome<Bot>>;
	}

	let { bot, reload }: Props = $props();

	let requesting = $state<BotCapability | null>(null);
	let announcement = $state<string | null>(null);

	const entries = $derived(
		BOT_CAPABILITIES.map((capability) => ({
			capability,
			grant: bot.capabilities.find((grant) => grant.capability === capability),
			ended: bot.endedCapabilities.find((grant) => grant.capability === capability),
			request: bot.openRequests.find((request) => request.capability === capability),
			decision: bot.lastDecisions.find((decision) => decision.capability === capability)
		}))
	);

	async function finishRequest(capability: BotCapability) {
		requesting = null;
		await reload();
		announcement = m.settings_developer_request_sent({
			capability: describeCapability(capability)
		});
	}
</script>

<SettingsPanel
	title={m.settings_developer_capabilities_title()}
	description={m.settings_developer_capabilities_text()}
>
	<StatusMessage message={announcement} />
	<ul class="capabilities">
		{#each entries as { capability, grant, ended, request, decision } (capability)}
			<li class="capability">
				<div class="heading">
					<h3>{describeCapability(capability)}</h3>
					<p class="muted">{describeCapabilityPurpose(capability)}</p>
				</div>
				{#if grant}
					<p>{m.settings_developer_granted({ date: formatDate(grant.grantedAt) })}</p>
					{#if grant.note}
						<p class="note" dir="auto">
							{m.settings_developer_moderation_note({ note: grant.note })}
						</p>
					{/if}
				{:else if request}
					<p>{m.settings_developer_request_open({ date: formatDate(request.requestedAt) })}</p>
					<p class="note" dir="auto">
						{m.settings_developer_request_reason_own({ reason: request.reason })}
					</p>
				{:else}
					<p>{m.settings_developer_not_granted()}</p>
				{/if}
				{#if ended && !grant}
					<div class="decision">
						<p>
							{m.settings_developer_grant_ended({
								granted: formatDate(ended.grantedAt),
								ended: formatDate(ended.endedAt)
							})}
						</p>
						{#if ended.note}
							<p class="note" dir="auto">
								{m.settings_developer_moderation_note({ note: ended.note })}
							</p>
						{/if}
					</div>
				{/if}
				{#if decision && !grant && !(ended && decision.decision === 'granted')}
					<div class="decision">
						<p>
							{m.settings_developer_last_decision({
								decision: describeDecision(decision.decision),
								date: formatDate(decision.decidedAt)
							})}
						</p>
						{#if decision.note}
							<p class="note" dir="auto">
								{m.settings_developer_moderation_note({ note: decision.note })}
							</p>
						{/if}
					</div>
				{/if}
				{#if !grant && !request && acceptsNewAccess(bot)}
					{#if requesting === capability}
						<CapabilityRequestForm
							botId={bot.id}
							{capability}
							{reload}
							onrequested={() => finishRequest(capability)}
							oncancel={() => (requesting = null)}
						/>
					{:else}
						<div>
							<Button
								onclick={() => {
									announcement = null;
									requesting = capability;
								}}
							>
								{m.settings_developer_request_access()}<span class="visually-hidden">
									{m.settings_developer_request_access_context({
										capability: describeCapability(capability)
									})}
								</span>
							</Button>
						</div>
					{/if}
				{/if}
			</li>
		{/each}
	</ul>
</SettingsPanel>

<style>
	.capabilities {
		display: grid;
		margin: 0;
		padding: 0;
		list-style: none;
	}

	.capability {
		display: grid;
		gap: var(--space-2);
		padding-block: var(--space-3);
		border-block-start: var(--border-width-thin) solid var(--color-border);
	}

	.heading {
		display: grid;
		gap: var(--space-1);
	}

	h3 {
		font-size: var(--font-size-md);
	}

	.muted {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	.note {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
		overflow-wrap: anywhere;
		white-space: pre-line;
	}

	.decision {
		display: grid;
		gap: var(--space-1);
		font-size: var(--font-size-sm);
	}
</style>
