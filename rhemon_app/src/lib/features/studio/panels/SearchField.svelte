<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import Search from '@lucide/svelte/icons/search';
	import X from '@lucide/svelte/icons/x';

	interface Props {
		label: string;
		placeholder: string;
		value: string;
		maxlength?: number;
		onkeydown?: (event: KeyboardEvent) => void;
	}

	let { label, placeholder, value = $bindable(), maxlength, onkeydown }: Props = $props();

	let input: HTMLInputElement | undefined = $state();

	function clear() {
		value = '';
		input?.focus();
	}

	function handleKeydown(event: KeyboardEvent) {
		if (event.key === 'Escape' && value !== '') {
			event.preventDefault();
			value = '';
			return;
		}
		onkeydown?.(event);
	}
</script>

<div class="search-field">
	<Search class="studio-icon search-icon" aria-hidden="true" />
	<input
		bind:this={input}
		bind:value
		type="search"
		aria-label={label}
		autocomplete="off"
		spellcheck="false"
		{placeholder}
		{maxlength}
		onkeydown={handleKeydown}
	/>
	{#if value !== ''}
		<button type="button" class="clear" aria-label={m.studio_search_clear()} onclick={clear}>
			<X class="studio-icon" aria-hidden="true" />
		</button>
	{/if}
</div>

<style>
	.search-field {
		position: relative;
		display: flex;
		align-items: center;
		min-inline-size: 0;
	}

	.search-field :global(.search-icon) {
		position: absolute;
		inset-inline-start: var(--studio-gap-3);
		inline-size: var(--studio-icon-size-sm);
		block-size: var(--studio-icon-size-sm);
		color: var(--studio-text-subtle);
		pointer-events: none;
	}

	input {
		flex: 1;
		min-inline-size: 0;
		block-size: var(--studio-control-height);
		padding-inline: calc(var(--studio-icon-size-sm) + var(--studio-gap-3) * 2)
			calc(var(--studio-control-height-sm) + var(--studio-gap-2));
		border: 1px solid transparent;
		border-radius: var(--studio-radius);
		background-color: var(--studio-raised);
		outline: none;
		font-size: var(--studio-font-size);
	}

	input::-webkit-search-cancel-button {
		appearance: none;
	}

	input::placeholder {
		color: var(--studio-text-subtle);
	}

	input:hover {
		border-color: var(--studio-border-strong);
	}

	input:focus {
		border-color: var(--studio-accent);
	}

	.clear {
		position: absolute;
		inset-inline-end: var(--studio-gap-1);
		display: grid;
		place-items: center;
		inline-size: var(--studio-control-height-sm);
		block-size: var(--studio-control-height-sm);
		border-radius: var(--studio-radius);
		color: var(--studio-text-subtle);
	}

	.clear:hover {
		background-color: var(--studio-hover);
		color: var(--studio-text);
	}

	.clear :global(.studio-icon) {
		inline-size: var(--studio-icon-size-sm);
		block-size: var(--studio-icon-size-sm);
	}
</style>
