<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { onMount } from 'svelte';
	import type { ApiOutcome } from '#lib/api/client.ts';
	import Button from '#lib/components/ui/Button.svelte';
	import TextArea from '#lib/components/ui/TextArea.svelte';
	import { isFailureCode } from '#lib/features/account-settings/failures.ts';
	import { focusFirstInvalidField } from '#lib/features/auth/focus.ts';
	import FormAlert from '#lib/features/auth/FormAlert.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { requestCapability, type Bot, type BotCapability } from './api.ts';
	import { describeBotFailure } from './failures.ts';
	import { describeCapability } from './labels.ts';
	import { validateRequestReason } from './validation.ts';

	interface Props {
		botId: string;
		capability: BotCapability;
		reload: () => Promise<ApiOutcome<Bot>>;
		onrequested: () => void;
		oncancel: () => void;
	}

	let { botId, capability, reload, onrequested, oncancel }: Props = $props();

	let form = $state<HTMLFormElement>();
	let reason = $state('');
	let reasonError = $state<string>();
	let failure = $state<string | null>(null);
	let sending = $state(false);

	onMount(() => {
		form?.querySelector('textarea')?.focus();
	});

	async function send(event: SubmitEvent) {
		event.preventDefault();
		if (sending) return;
		failure = null;
		reasonError = validateRequestReason(reason) ?? undefined;
		if (reasonError) {
			await focusFirstInvalidField(form);
			return;
		}
		sending = true;
		const result = await requestCapability(botId, capability, reason.trim());
		sending = false;
		if (result.ok) {
			onrequested();
			return;
		}
		if (isFailureCode(result.failure, 'invalid_bot')) {
			reasonError = m.settings_developer_request_reason_invalid();
			await focusFirstInvalidField(form);
			return;
		}
		failure = describeBotFailure(result.failure);
		if (
			isFailureCode(result.failure, 'request_pending') ||
			isFailureCode(result.failure, 'capability_granted') ||
			isFailureCode(result.failure, 'bot_rules_outdated')
		) {
			await reload();
		}
	}
</script>

<form method="post" novalidate aria-busy={sending} bind:this={form} onsubmit={send}>
	{#if failure}
		<FormAlert title={m.settings_developer_request_failed()} message={failure} />
	{/if}
	<TextArea
		label={m.settings_developer_request_reason({ capability: describeCapability(capability) })}
		name="request_reason"
		bind:value={reason}
		hint={m.settings_developer_request_reason_hint()}
		error={reasonError}
		dir="auto"
		rows={4}
		required
	/>
	<div class="actions">
		<Button type="submit" variant="primary" pending={sending}>
			{m.settings_developer_request_submit()}
		</Button>
		<Button variant="quiet" disabled={sending} onclick={oncancel}>
			{m.settings_developer_cancel()}
		</Button>
	</div>
</form>

<style>
	form {
		display: grid;
		gap: var(--space-3);
		max-inline-size: var(--size-auth-column);
	}

	.actions {
		display: flex;
		flex-wrap: wrap;
		gap: var(--space-2);
	}
</style>
