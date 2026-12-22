<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { LoaderCircle, Search } from '@lucide/svelte';
	import { untrack } from 'svelte';
	import { afterNavigate, beforeNavigate } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { navigating } from '$app/state';
	import { m } from '#lib/paraglide/messages.js';
	import { MAX_SEARCH_LENGTH } from './api.ts';

	interface Props {
		variant?: 'compact' | 'prominent';
		action?: string;
		value?: string;
		label?: string;
		landmarkLabel?: string;
	}

	const id = $props.id();

	let {
		variant = 'compact',
		action = resolve('/search'),
		value = '',
		label = m.common_search_site(),
		landmarkLabel = m.navigation_search()
	}: Props = $props();

	let text = $state(untrack(() => value));
	let textBeforeNavigation = '';
	let appliedValue = untrack(() => value);

	beforeNavigate(() => {
		textBeforeNavigation = text;
	});

	afterNavigate(() => {
		const editedMeanwhile = text !== textBeforeNavigation;
		if (value !== appliedValue && !editedMeanwhile) text = value;
		appliedValue = value;
	});

	const searching = $derived(navigating.to?.url.pathname === action);
	const Icon = $derived(searching ? LoaderCircle : Search);
</script>

<form
	role="search"
	aria-label={landmarkLabel}
	{action}
	method="get"
	class={['search-form', variant]}
>
	<label for={id} class="visually-hidden">{label}</label>
	<Icon class={['search-icon', { searching }]} aria-hidden="true" />
	<input
		{id}
		bind:value={text}
		type="search"
		name="q"
		maxlength={MAX_SEARCH_LENGTH}
		placeholder={label}
		autocomplete="off"
		spellcheck="false"
		enterkeyhint="search"
	/>
	{#if variant === 'prominent'}
		<button type="submit">{m.search_submit()}</button>
	{/if}
</form>

<style>
	.search-form {
		position: relative;
		display: flex;
		align-items: center;
		inline-size: 100%;
	}

	.search-form :global(.search-icon) {
		position: absolute;
		inset-inline-start: var(--space-3);
		inline-size: var(--size-icon);
		block-size: var(--size-icon);
		color: var(--color-text-muted);
		pointer-events: none;
	}

	input {
		flex: 1;
		inline-size: 0;
		min-inline-size: 0;
		padding-inline: calc(var(--space-3) + var(--size-icon) + var(--space-2)) var(--space-3);
		border: var(--border-width-thin) solid var(--color-control-border);
		border-radius: var(--radius-md);
		background-color: var(--color-surface);
		color: var(--color-text);
		transition: border-color var(--duration-fast) var(--easing-standard);
	}

	input::placeholder {
		color: var(--color-text-muted);
		opacity: 1;
		text-overflow: ellipsis;
	}

	input:hover {
		border-color: var(--search-field-hover-border, var(--color-text-muted));
	}

	input:focus-visible {
		border-color: var(--color-focus-ring);
		outline-offset: 0;
	}

	input::-webkit-search-cancel-button {
		cursor: pointer;
	}

	.compact input {
		block-size: var(--size-control);
		background-color: var(--search-field-background, var(--color-surface-muted));
		font-size: var(--font-size-sm);
	}

	.compact input:focus-visible {
		background-color: var(--color-surface);
	}

	.prominent {
		block-size: var(--size-control-lg);
		border: var(--border-width-thin) solid var(--color-control-border);
		border-radius: var(--radius-md);
		background-color: var(--color-surface);
		transition: border-color var(--duration-fast) var(--easing-standard);
	}

	.prominent:hover {
		border-color: var(--color-text-muted);
	}

	.prominent:has(input:focus-visible) {
		border-color: var(--color-focus-ring);
		outline: var(--border-width-thick) solid var(--color-focus-ring);
		outline-offset: var(--border-width-thick);
	}

	.prominent input {
		block-size: 100%;
		border: none;
		border-radius: var(--radius-md) 0 0 var(--radius-md);
		background-color: transparent;
		font-size: var(--font-size-lg);
	}

	.prominent input:focus-visible {
		outline: none;
	}

	.prominent :global(.search-icon) {
		inline-size: var(--size-icon-lg);
		block-size: var(--size-icon-lg);
	}

	.prominent button {
		align-self: stretch;
		margin: var(--search-button-margin, calc(-1 * var(--border-width-thin)));
		padding-inline: var(--space-5);
		border: none;
		border-inline-start: var(--search-button-divider, none);
		border-radius: 0 var(--radius-md) var(--radius-md) 0;
		background-color: var(--search-button-background, var(--color-action));
		color: var(--search-button-color, var(--color-on-action));
		font-weight: var(--font-weight-medium);
		cursor: pointer;
		transition: background-color var(--duration-fast) var(--easing-standard);
	}

	.prominent button:hover {
		background-color: var(--search-button-hover-background, var(--color-action-hover));
	}

	.prominent button:focus-visible {
		outline-color: var(--search-button-color, var(--color-on-action));
		outline-offset: calc(-1 * var(--space-1));
	}

	@media (prefers-reduced-motion: no-preference) {
		.search-form :global(.searching) {
			animation: spin var(--duration-rotation) linear infinite;
		}
	}

	@keyframes spin {
		to {
			rotate: 1turn;
		}
	}

	@media (width < 30rem) {
		.prominent button {
			padding-inline: var(--space-4);
		}
	}
</style>
