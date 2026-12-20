<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { getContentDirection } from '#lib/features/documents/content-language.ts';
	import { formatLanguageName } from '#lib/features/documents/language-name.ts';
	import InlineMessage from '#lib/i18n/InlineMessage.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { resolveHistoryPath, resolveRevisionPath } from './address.ts';
	import type { TranslationSource } from './api.ts';
	import { formatRevisionDate } from './format.ts';

	interface Props {
		source: TranslationSource;
	}

	let { source }: Props = $props();
</script>

<p>
	<InlineMessage message={(link: string) => m.article_origin({ source: link })}>
		<a href={resolveRevisionPath(source, source.revisionId)}>
			<InlineMessage
				message={(title: string, date: string) =>
					m.article_origin_source({
						title,
						language: formatLanguageName(source.language),
						date
					})}
			>
				<bdi lang={source.language} dir={getContentDirection(source.language)}>{source.title}</bdi>
				{#snippet second()}<time datetime={source.createdAt}>
						{formatRevisionDate(source.createdAt)}
					</time>{/snippet}
			</InlineMessage>
		</a>
	</InlineMessage>
	<span aria-hidden="true">·</span>
	<a href={resolveHistoryPath(source)}>{m.article_origin_contributors()}</a>
</p>

<style>
	p {
		overflow-wrap: anywhere;
	}
</style>
