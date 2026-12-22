<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import Button from '#lib/components/ui/Button.svelte';
	import Dialog from '#lib/components/ui/Dialog.svelte';
	import FormAlert from '#lib/features/auth/FormAlert.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { retireBot, type Bot } from './api.ts';
	import { describeBotFailure, isOutdatedBotFailure } from './failures.ts';

	interface Props {
		bot: Bot;
		onretired: (bot: Bot) => void;
		onclose: () => void;
		onoutdated: () => void;
	}

	let { bot, onretired, onclose, onoutdated }: Props = $props();

	let failure = $state<string | null>(null);
	let retiring = $state(false);
	let outdated = false;

	async function retire() {
		if (retiring) return;
		failure = null;
		retiring = true;
		const result = await retireBot(bot.id);
		retiring = false;
		if (result.ok) {
			onretired(result.value);
			return;
		}
		failure = describeBotFailure(result.failure);
		outdated = isOutdatedBotFailure(result.failure);
	}
</script>

<Dialog
	title={m.settings_developer_retire_title({ username: bot.username })}
	description={m.settings_developer_retire_text()}
	busy={retiring}
	onclose={() => {
		onclose();
		if (outdated) onoutdated();
	}}
>
	{#snippet children(close)}
		<div class="content">
			{#if failure}
				<FormAlert title={m.settings_developer_change_failed()} message={failure} />
			{/if}
			<div class="actions">
				<Button disabled={retiring} onclick={close}>{m.settings_developer_cancel()}</Button>
				<Button variant="primary" pending={retiring} onclick={() => void retire()}>
					{m.settings_developer_retire_confirm()}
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
