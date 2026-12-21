<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { CircleAlert, CircleCheck } from '@lucide/svelte';
	import { onMount } from 'svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { loadAccountDetails, type AccountDetails } from './api.ts';
	import DataExport from './DataExport.svelte';
	import { describeSettingsFailure } from './failures.ts';
	import { formatDate } from './format.ts';
	import LoadFailure from './LoadFailure.svelte';
	import SettingsPanel from './SettingsPanel.svelte';

	let account = $state<AccountDetails | null>(null);
	let loadError = $state<string | null>(null);

	onMount(() => {
		void load();
	});

	async function load() {
		loadError = null;
		const result = await loadAccountDetails();
		if (result.ok) {
			account = result.value;
		} else {
			loadError = describeSettingsFailure(result.failure);
		}
	}
</script>

<SettingsPanel title={m.settings_account_title()} description={m.settings_account_description()}>
	{#if loadError}
		<LoadFailure title={m.settings_account_load_failed()} message={loadError} onretry={load} />
	{:else if account === null}
		<p class="loading" role="status">{m.settings_account_loading()}</p>
	{:else}
		<dl class="details">
			<div class="row">
				<dt>{m.auth_username()}</dt>
				<dd>@{account.username}</dd>
			</div>
			<div class="row">
				<dt>{m.auth_email()}</dt>
				<dd>
					<span class="email">{account.email ?? m.settings_account_no_email()}</span>
					{#if account.email}
						<span class={['status', account.emailVerified ? 'verified' : 'unverified']}>
							{#if account.emailVerified}
								<CircleCheck aria-hidden="true" />
								{m.settings_account_verified()}
							{:else}
								<CircleAlert aria-hidden="true" />
								{m.settings_account_unverified()}
							{/if}
						</span>
					{/if}
				</dd>
			</div>
			<div class="row">
				<dt>{m.settings_account_member_since()}</dt>
				<dd><time datetime={account.registeredAt}>{formatDate(account.registeredAt)}</time></dd>
			</div>
		</dl>
		<DataExport username={account.username} />
	{/if}
</SettingsPanel>

<style>
	.loading {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	.details {
		display: grid;
		border-block-start: var(--border-width-thin) solid var(--color-border);
	}

	.row {
		display: grid;
		gap: var(--space-1);
		padding-block: var(--space-3);
		border-block-end: var(--border-width-thin) solid var(--color-border);
	}

	dt {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	dd {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: var(--space-1) var(--space-3);
		margin: 0;
	}

	.email {
		overflow-wrap: anywhere;
	}

	.status {
		display: inline-flex;
		align-items: center;
		gap: var(--space-1);
		font-size: var(--font-size-sm);
		font-weight: var(--font-weight-medium);
	}

	.status :global(svg) {
		inline-size: var(--size-icon);
		block-size: var(--size-icon);
	}

	.verified {
		color: var(--color-success);
	}

	.unverified {
		color: var(--color-warning);
	}

	@media (width >= 40rem) {
		.row {
			grid-template-columns: var(--size-settings-label) minmax(0, 1fr);
			align-items: baseline;
		}
	}
</style>
