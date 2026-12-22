<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts" generics="Value extends string">
	import Check from '@lucide/svelte/icons/check';
	import ChevronDown from '@lucide/svelte/icons/chevron-down';
	import type { ClassValue } from 'svelte/elements';
	import type { Choice, ChoiceIcon } from './choice-menu.ts';
	import { Menu } from './menu.svelte.ts';

	interface Props {
		class?: ClassValue;
		label: string;
		triggerLabel: string;
		choices: readonly Choice<Value>[];
		current: Value;
		icon: ChoiceIcon;
		text?: string;
		placement?: 'above' | 'below';
		onselect: (value: Value) => void;
	}

	let {
		class: className,
		label,
		triggerLabel,
		choices,
		current,
		icon: TriggerIcon,
		text,
		placement = 'above',
		onselect
	}: Props = $props();

	const menuId = $props.id();
	const menu = new Menu();

	function select(value: Value) {
		menu.close({ restoreFocus: true });
		onselect(value);
	}
</script>

<div class={['choice-menu', className]} bind:this={menu.container}>
	<button
		bind:this={menu.trigger}
		type="button"
		class="trigger"
		aria-label={triggerLabel}
		title={triggerLabel}
		aria-haspopup="menu"
		aria-expanded={menu.open}
		aria-controls={menuId}
		onclick={menu.toggle}
		onkeydown={menu.handleTriggerKeydown}
	>
		<TriggerIcon class="choice-icon" aria-hidden="true" />
		{#if text}
			<span class="current">{text}</span>
			<ChevronDown class="choice-icon chevron" aria-hidden="true" />
		{/if}
	</button>
	<div
		bind:this={menu.list}
		id={menuId}
		class={['list', placement]}
		role="menu"
		tabindex="-1"
		aria-label={label}
		hidden={!menu.open}
		onkeydown={menu.handleListKeydown}
	>
		{#each choices as { value, label: choiceLabel, icon: Icon, lang, dir } (value)}
			<button
				type="button"
				role="menuitemradio"
				tabindex="-1"
				aria-checked={value === current}
				{lang}
				{dir}
				onclick={() => select(value)}
			>
				{#if Icon}<Icon class="choice-icon" aria-hidden="true" />{/if}
				<span class="choice-label">{choiceLabel}</span>
				{#if value === current}<Check class="choice-icon" aria-hidden="true" />{/if}
			</button>
		{/each}
	</div>
</div>

<style>
	.choice-menu {
		position: relative;
		min-inline-size: 0;
	}

	button {
		display: flex;
		align-items: center;
		gap: var(--space-2);
		block-size: var(--size-control);
		padding-inline: var(--space-3);
		border: var(--border-width-thin) solid transparent;
		border-radius: var(--radius-md);
		background-color: transparent;
		color: var(--color-text);
		font-size: var(--font-size-sm);
		font-weight: var(--font-weight-medium);
		cursor: pointer;
		transition: border-color var(--duration-fast) var(--easing-standard);
	}

	.trigger {
		justify-content: center;
		min-inline-size: var(--size-control);
		max-inline-size: 100%;
		padding-inline: var(--tool-padding, var(--space-3));
		border-color: var(--tool-border, var(--color-control-border));
		background-color: var(--tool-background, var(--color-surface));
	}

	.trigger:hover {
		border-color: var(--chrome-hover-border, var(--color-text));
	}

	.trigger:hover .current {
		text-decoration: var(--chrome-hover-decoration, none);
	}

	.trigger :global(.chevron) {
		transition: rotate var(--duration-fast) var(--easing-standard);
	}

	.trigger[aria-expanded='true'] :global(.chevron) {
		rotate: 180deg;
	}

	.current {
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}

	button :global(.choice-icon) {
		flex: none;
		inline-size: var(--size-icon);
		block-size: var(--size-icon);
		color: var(--color-text-muted);
	}

	.list {
		position: absolute;
		inset-block-end: calc(100% + var(--space-2));
		inset-inline-start: 0;
		z-index: var(--layer-overlay);
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		inline-size: max-content;
		min-inline-size: 100%;
		max-inline-size: min(var(--size-language-menu), 100vw - 2 * var(--space-4));
		max-block-size: min(var(--size-language-menu), 50dvh);
		padding: var(--space-1);
		overflow-y: auto;
		overscroll-behavior: contain;
		border: var(--border-width-thin) solid var(--color-border);
		border-radius: var(--radius-md);
		background-color: var(--color-surface);
		box-shadow: var(--shadow-md);
	}

	.list.below {
		inset-block: calc(100% + var(--space-2)) auto;
		inset-inline: auto 0;
	}

	.list[hidden] {
		display: none;
	}

	.list button {
		block-size: auto;
		min-block-size: var(--size-control);
		overflow-wrap: anywhere;
		text-align: start;
		border-radius: var(--radius-sm);
	}

	.choice-label {
		flex: 1;
	}

	.list button:hover,
	.list button:focus-visible {
		background-color: var(--color-surface-muted);
	}

	.list button:focus-visible {
		outline-offset: calc(-1 * var(--border-width-thick));
	}

	@media (width >= 48rem) {
		.list {
			inset-inline: auto 0;
		}
	}
</style>
