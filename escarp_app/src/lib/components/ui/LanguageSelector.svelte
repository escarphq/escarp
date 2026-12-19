<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { chooseLocale } from '#lib/i18n/locale-navigation.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { getLocale, getTextDirection, locales } from '#lib/paraglide/runtime.js';

	const languages = locales.map((locale) => ({
		locale,
		name: new Intl.DisplayNames(locale, { type: 'language' }).of(locale) ?? locale
	}));
</script>

<div class="language-selector" role="group" aria-label={m.language_label()}>
	{#each languages as { locale, name } (locale)}
		<button
			type="button"
			lang={locale}
			dir={getTextDirection(locale)}
			aria-pressed={locale === getLocale()}
			onclick={() => void chooseLocale(locale)}
		>
			{name}
		</button>
	{/each}
</div>

<style>
	.language-selector {
		display: inline-flex;
		flex-wrap: wrap;
		gap: var(--space-1);
		padding: var(--space-1);
		border-radius: var(--radius-md);
		background-color: var(--color-surface-muted);
	}

	button {
		block-size: var(--size-control-sm);
		padding-inline: var(--space-3);
		border: var(--border-width-thin) solid transparent;
		border-radius: var(--radius-md);
		background-color: transparent;
		color: var(--color-text-muted);
		font: inherit;
		font-size: var(--font-size-sm);
		font-weight: var(--font-weight-medium);
		cursor: pointer;
		transition:
			background-color var(--duration-fast) var(--easing-standard),
			color var(--duration-fast) var(--easing-standard);
	}

	button:hover {
		color: var(--color-text);
	}

	button[aria-pressed='true'] {
		border-color: var(--color-control-border);
		background-color: var(--color-surface);
		color: var(--color-text);
	}
</style>
