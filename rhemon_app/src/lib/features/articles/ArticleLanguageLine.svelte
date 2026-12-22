<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { formatLanguageName } from '#lib/features/documents/language-name.ts';
	import InlineMessage from '#lib/i18n/InlineMessage.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { resolveLanguageHistoryPath } from './address.ts';
	import type { ArticleHeading } from './api.ts';
	import { formatRevisionDate } from './format.ts';

	interface Props {
		article: ArticleHeading;
		changedAt: string | null;
	}

	let { article, changedAt }: Props = $props();
</script>

<p>
	<span>
		<InlineMessage message={(name: string) => m.language_current({ language: name })}>
			<strong>{formatLanguageName(article.language)}</strong>
		</InlineMessage>
	</span>
	{#if changedAt}
		<span class="changed">
			<InlineMessage message={(date: string) => m.language_last_changed({ date })}>
				<time datetime={changedAt}>{formatRevisionDate(changedAt)}</time>
			</InlineMessage>
		</span>
	{/if}
	<a href={resolveLanguageHistoryPath(article)}>{m.language_history()}</a>
</p>

<style>
	p {
		display: grid;
		gap: var(--space-1);
		font-size: var(--font-size-sm);
		line-height: var(--line-height-normal);
	}

	span {
		min-inline-size: 0;
		overflow-wrap: anywhere;
	}

	strong {
		font-weight: var(--font-weight-semibold);
	}

	.changed {
		color: var(--color-text-muted);
	}
</style>
