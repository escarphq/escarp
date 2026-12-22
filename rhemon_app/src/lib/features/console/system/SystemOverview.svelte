<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { onMount } from 'svelte';
	import type { ApiFailure } from '#lib/api/client.ts';
	import Button from '#lib/components/ui/Button.svelte';
	import LoadFailure from '#lib/features/account-settings/LoadFailure.svelte';
	import { describeSettingsFailure } from '#lib/features/account-settings/failures.ts';
	import { m } from '#lib/paraglide/messages.js';
	import ConsolePanel from '../ConsolePanel.svelte';
	import { loadSystemStatus, type SystemStatus } from './api.ts';
	import SystemStatusView from './SystemStatusView.svelte';

	let status = $state.raw<SystemStatus | null>(null);
	let failure = $state.raw<ApiFailure | null>(null);
	let loading = $state(false);

	onMount(() => void load());

	async function load() {
		if (loading) return;
		loading = true;
		failure = null;
		const result = await loadSystemStatus();
		loading = false;
		if (result.ok) status = result.value;
		else failure = result.failure;
	}
</script>

<ConsolePanel title={m.console_system_title()} description={m.console_system_description()}>
	{#snippet actions()}
		<Button pending={loading} onclick={() => void load()}>{m.console_system_refresh()}</Button>
	{/snippet}
	{#if failure}
		<LoadFailure
			title={m.console_system_failed()}
			message={describeSettingsFailure(failure)}
			onretry={() => void load()}
		/>
	{/if}
	{#if status}
		<SystemStatusView {status} />
	{:else if !failure}
		<p class="note" role="status">{m.console_list_loading()}</p>
	{/if}
</ConsolePanel>

<style>
	.note {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}
</style>
