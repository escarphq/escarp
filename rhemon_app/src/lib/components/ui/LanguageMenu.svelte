<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import Check from '@lucide/svelte/icons/check';
	import ChevronDown from '@lucide/svelte/icons/chevron-down';
	import Globe from '@lucide/svelte/icons/globe';
	import { INTERFACE_LANGUAGES } from '#lib/i18n/languages.ts';
	import { chooseLocale } from '#lib/i18n/locale-navigation.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { getLocale, type Locale } from '#lib/paraglide/runtime.js';
	import { Menu } from './menu.svelte.ts';

	const menuId = $props.id();
	const menu = new Menu();
	const currentLocale = getLocale();
	const currentName = INTERFACE_LANGUAGES.find(({ locale }) => locale === currentLocale)?.name;

	function selectLanguage(locale: Locale) {
		menu.close({ restoreFocus: true });
		void chooseLocale(locale);
	}
</script>

<div class="language-menu" bind:this={menu.container}>
	<button
		bind:this={menu.trigger}
		type="button"
		class="trigger"
		aria-label={`${m.language_label()}: ${currentName}`}
		aria-haspopup="menu"
		aria-expanded={menu.open}
		aria-controls={menuId}
		onclick={menu.toggle}
		onkeydown={menu.handleTriggerKeydown}
	>
		<Globe class="language-icon" aria-hidden="true" />
		<span class="current">{currentName}</span>
		<ChevronDown class="language-icon chevron" aria-hidden="true" />
	</button>
	<div
		bind:this={menu.list}
		id={menuId}
		class="list"
		role="menu"
		tabindex="-1"
		aria-label={m.language_label()}
		hidden={!menu.open}
		onkeydown={menu.handleListKeydown}
	>
		{#each INTERFACE_LANGUAGES as { locale, name, direction } (locale)}
			<button
				type="button"
				role="menuitemradio"
				tabindex="-1"
				aria-checked={locale === currentLocale}
				lang={locale}
				dir={direction}
				onclick={() => selectLanguage(locale)}
			>
				{name}
				{#if locale === currentLocale}<Check class="language-icon" aria-hidden="true" />{/if}
			</button>
		{/each}
	</div>
</div>

<style>
	.language-menu {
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
		max-inline-size: 100%;
		border-color: var(--color-control-border);
		background-color: var(--color-surface);
	}

	.trigger:hover {
		border-color: var(--color-text);
	}

	button :global(.language-icon) {
		flex: none;
		inline-size: var(--size-icon);
		block-size: var(--size-icon);
		color: var(--color-text-muted);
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

	.list[hidden] {
		display: none;
	}

	.list button {
		justify-content: space-between;
		block-size: auto;
		min-block-size: var(--size-control);
		overflow-wrap: anywhere;
		text-align: start;
		border-radius: var(--radius-sm);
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
