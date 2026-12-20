<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { formatLanguageName } from '#lib/features/documents/language-name.ts';
	import InlineMessage from '#lib/i18n/InlineMessage.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { resolveArticlePath } from './address.ts';
	import type { ArticleHeading } from './api.ts';
	import ArticleAddressText from './ArticleAddressText.svelte';

	interface Props {
		article: ArticleHeading;
	}

	let { article }: Props = $props();
</script>

<p>
	<span>
		<InlineMessage message={(name: string) => m.language_current({ language: name })}>
			<strong>{formatLanguageName(article.language)}</strong>
		</InlineMessage>
	</span>
	<span>
		<InlineMessage message={(address: string) => m.address_current({ address })}>
			<a href={resolveArticlePath(article)}><ArticleAddressText address={article} /></a>
		</InlineMessage>
	</span>
</p>

<style>
	p {
		display: flex;
		flex-wrap: wrap;
		align-items: baseline;
		gap: var(--space-1) var(--space-3);
		font-size: var(--font-size-sm);
		line-height: var(--line-height-normal);
	}

	strong {
		font-weight: var(--font-weight-semibold);
	}
</style>
