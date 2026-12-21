<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { getContentDirection } from '#lib/features/documents/content-language.ts';
	import { formatLanguageName } from '#lib/features/documents/language-name.ts';
	import InlineMessage from '#lib/i18n/InlineMessage.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { resolveArticlePath } from './address.ts';
	import type { ArticleVersion } from './api.ts';
	import { displayArticleTitle, isTitleMissing } from './title.ts';

	interface Props {
		version: ArticleVersion;
	}

	let { version }: Props = $props();
</script>

{#snippet label()}
	<InlineMessage
		message={(title: string) =>
			m.language_history_version({ title, language: formatLanguageName(version.language) })}
	>
		<bdi
			lang={isTitleMissing(version.title) ? undefined : version.language}
			dir={isTitleMissing(version.title) ? undefined : getContentDirection(version.language)}
		>
			{displayArticleTitle(version.title)}
		</bdi>
	</InlineMessage>
{/snippet}

{#if version.addressRemoved}
	<span>{@render label()}</span>
{:else}
	<a href={resolveArticlePath(version)}>{@render label()}</a>
{/if}

<style>
	a,
	span {
		overflow-wrap: anywhere;
	}
</style>
