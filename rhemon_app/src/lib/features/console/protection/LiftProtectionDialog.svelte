<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import Button from '#lib/components/ui/Button.svelte';
	import Dialog from '#lib/components/ui/Dialog.svelte';
	import FormAlert from '#lib/features/auth/FormAlert.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { liftProtection } from './api.ts';
	import { describeProtectionFailure } from './failures.ts';

	interface Props {
		articleId: string;
		onlifted: () => void;
		onclose: () => void;
	}

	let { articleId, onlifted, onclose }: Props = $props();

	let failure = $state<string | null>(null);
	let lifting = $state(false);

	async function lift() {
		if (lifting) return;
		failure = null;
		lifting = true;
		const result = await liftProtection(articleId);
		lifting = false;
		if (result.ok) onlifted();
		else failure = describeProtectionFailure(result.failure);
	}
</script>

<Dialog
	title={m.console_protection_lift_title()}
	description={m.console_protection_lift_text()}
	busy={lifting}
	{onclose}
>
	{#snippet children(close)}
		{#if failure}
			<FormAlert title={m.console_protection_lift_failed()} message={failure} />
		{/if}
		<div class="actions">
			<Button disabled={lifting} onclick={close}>{m.console_cancel()}</Button>
			<Button variant="primary" pending={lifting} onclick={() => void lift()}>
				{m.console_protection_lift()}
			</Button>
		</div>
	{/snippet}
</Dialog>

<style>
	.actions {
		display: flex;
		flex-wrap: wrap;
		justify-content: flex-end;
		gap: var(--space-2);
	}
</style>
