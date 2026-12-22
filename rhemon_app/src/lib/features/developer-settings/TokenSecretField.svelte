<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import Button from '#lib/components/ui/Button.svelte';
	import { m } from '#lib/paraglide/messages.js';

	interface Props {
		secret: string;
		describedBy?: string;
	}

	let { secret, describedBy }: Props = $props();

	const id = $props.id();

	let copyState = $state<'idle' | 'copied' | 'failed'>('idle');

	async function copy() {
		try {
			await navigator.clipboard.writeText(secret);
			copyState = 'copied';
		} catch {
			copyState = 'failed';
		}
	}

	function selectAll(event: FocusEvent) {
		if (event.currentTarget instanceof HTMLInputElement) event.currentTarget.select();
	}
</script>

<div class="secret-field">
	<label for={id}>{m.settings_developer_token_secret()}</label>
	<div class="row">
		<input
			{id}
			type="text"
			name="bot_token_secret"
			readonly
			value={secret}
			autocomplete="off"
			spellcheck="false"
			autocapitalize="none"
			aria-describedby={describedBy}
			onfocus={selectAll}
		/>
		<Button
			aria-label={m.settings_developer_copy_named({ label: m.settings_developer_token_secret() })}
			onclick={() => void copy()}
		>
			{m.settings_developer_copy()}
		</Button>
	</div>
	<p class="state" role="status">
		{#if copyState === 'copied'}
			{m.settings_developer_copied()}
		{:else if copyState === 'failed'}
			{m.settings_developer_copy_failed()}
		{/if}
	</p>
</div>

<style>
	.secret-field {
		display: grid;
		gap: var(--space-1);
	}

	label {
		font-weight: var(--font-weight-medium);
	}

	.row {
		display: flex;
		gap: var(--space-2);
	}

	input {
		flex: 1 1 auto;
		min-inline-size: 0;
		min-block-size: var(--size-control);
		padding-inline: var(--space-3);
		border: var(--border-width-thin) solid var(--color-control-border);
		border-radius: var(--radius-sm);
		background: var(--color-surface-muted);
		color: var(--color-text);
		font-family: var(--font-family-mono);
		font-size: var(--font-size-sm);
	}

	.state {
		min-block-size: 1lh;
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}
</style>
