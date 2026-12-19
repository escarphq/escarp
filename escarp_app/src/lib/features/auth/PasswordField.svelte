<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { Eye, EyeOff } from '@lucide/svelte';
	import type { HTMLInputAttributes } from 'svelte/elements';
	import TextField from '#lib/components/ui/TextField.svelte';
	import { m } from '#lib/paraglide/messages.js';

	interface Props extends Omit<HTMLInputAttributes, 'type' | 'value' | 'autocomplete'> {
		label: string;
		value?: string;
		autocomplete: 'current-password' | 'new-password';
		visible?: boolean;
		hint?: string;
		error?: string;
	}

	const generatedId = $props.id();

	let {
		value = $bindable(''),
		visible = $bindable(false),
		id = generatedId,
		...rest
	}: Props = $props();

	const toggleLabel = $derived(visible ? m.auth_password_hide() : m.auth_password_show());
</script>

<TextField
	{...rest}
	{id}
	bind:value
	type={visible ? 'text' : 'password'}
	autocapitalize="none"
	spellcheck="false"
>
	{#snippet trailing()}
		<button
			type="button"
			class="visibility-toggle"
			aria-controls={id}
			aria-pressed={visible}
			aria-label={m.auth_password_show()}
			title={toggleLabel}
			onclick={() => (visible = !visible)}
		>
			{#if visible}
				<EyeOff aria-hidden="true" />
			{:else}
				<Eye aria-hidden="true" />
			{/if}
		</button>
	{/snippet}
</TextField>

<style>
	.visibility-toggle {
		display: grid;
		place-items: center;
		inline-size: var(--size-control-sm);
		block-size: var(--size-control-sm);
		padding: 0;
		border: none;
		border-radius: var(--radius-sm);
		background-color: transparent;
		color: var(--color-text-muted);
		cursor: pointer;
		transition:
			background-color var(--duration-fast) var(--easing-standard),
			color var(--duration-fast) var(--easing-standard);
	}

	.visibility-toggle:hover {
		background-color: var(--color-surface-muted);
		color: var(--color-text);
	}

	.visibility-toggle :global(svg) {
		inline-size: var(--size-icon);
		block-size: var(--size-icon);
	}
</style>
