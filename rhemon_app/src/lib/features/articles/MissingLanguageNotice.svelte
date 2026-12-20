<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { formatLanguageName } from '#lib/features/documents/language-name.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { resolveTranslationPath } from './address.ts';

	interface Props {
		locale: string;
		articleId: string;
		translatable: boolean;
	}

	let { locale, articleId, translatable }: Props = $props();
</script>

<p class="missing-language">
	{m.article_versions_missing({ language: formatLanguageName(locale) })}
	{#if translatable}
		<a href={resolveTranslationPath(articleId, locale)}>{m.article_versions_translate()}</a>
	{/if}
</p>

<style>
	.missing-language {
		margin-block-start: calc(-1 * var(--space-3));
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
		line-height: var(--line-height-normal);
	}
</style>
