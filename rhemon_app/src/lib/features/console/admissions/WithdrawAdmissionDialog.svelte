<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import Button from '#lib/components/ui/Button.svelte';
	import Dialog from '#lib/components/ui/Dialog.svelte';
	import FormAlert from '#lib/features/auth/FormAlert.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import type { IdentityReference } from '../identities/api.ts';
	import { withdrawAdmission } from './api.ts';
	import { describeAdmissionFailure } from './failures.ts';

	interface Props {
		account: IdentityReference;
		onwithdrawn: () => void;
		onclose: () => void;
	}

	let { account, onwithdrawn, onclose }: Props = $props();

	let failure = $state<string | null>(null);
	let withdrawing = $state(false);

	async function withdraw() {
		if (withdrawing) return;
		failure = null;
		withdrawing = true;
		const result = await withdrawAdmission(account.id);
		withdrawing = false;
		if (result.ok) onwithdrawn();
		else failure = describeAdmissionFailure(result.failure);
	}
</script>

<Dialog
	title={m.console_admissions_withdraw_title({ username: account.username })}
	description={m.console_admissions_withdraw_text()}
	busy={withdrawing}
	{onclose}
>
	{#snippet children(close)}
		<div class="content">
			{#if failure}
				<FormAlert title={m.console_admissions_withdraw_failed()} message={failure} />
			{/if}
			<div class="actions">
				<Button disabled={withdrawing} onclick={close}>{m.console_cancel()}</Button>
				<Button variant="primary" pending={withdrawing} onclick={() => void withdraw()}>
					{m.console_admissions_withdraw()}
				</Button>
			</div>
		</div>
	{/snippet}
</Dialog>

<style>
	.content {
		display: grid;
		gap: var(--space-4);
	}

	.actions {
		display: flex;
		flex-wrap: wrap;
		justify-content: flex-end;
		gap: var(--space-2);
	}
</style>
