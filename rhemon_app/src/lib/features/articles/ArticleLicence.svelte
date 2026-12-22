<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import InlineMessage from '#lib/i18n/InlineMessage.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { resolveHistoryPath, type ArticleAddress } from './address.ts';
	import { describeLicenceTerms, type Licence } from './licence.ts';

	interface Props {
		licence: Licence;
		address: ArticleAddress;
		scope: 'article' | 'revision';
	}

	let { licence, address, scope }: Props = $props();

	const terms = $derived(describeLicenceTerms(licence));

	function describeLicence(link: string, history: string): string {
		return scope === 'article'
			? m.article_licence({ licence: link, history })
			: m.revision_licence({ licence: link, history });
	}
</script>

<p class="licence">
	<InlineMessage message={describeLicence}>
		{#if terms.url}
			<a href={terms.url} rel="external license noopener noreferrer">{terms.shortName}</a>
		{:else}
			{terms.shortName}
		{/if}
		{#snippet second()}<a href={resolveHistoryPath(address)}>
				{m.article_licence_history()}
			</a>{/snippet}
	</InlineMessage>
	{m.article_licence_media()}
</p>

<style>
	.licence {
		color: var(--color-text-muted);
		font-size: var(--font-size-meta);
		overflow-wrap: anywhere;
	}
</style>
