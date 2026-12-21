<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { describeLicenceTerms, type Licence } from '#lib/features/articles/licence.ts';
	import InlineMessage from '#lib/i18n/InlineMessage.svelte';
	import { m } from '#lib/paraglide/messages.js';

	interface Props {
		licence: Licence;
	}

	let { licence }: Props = $props();

	const terms = $derived(describeLicenceTerms(licence));
</script>

<p class="licence">
	<InlineMessage message={(link: string) => m.profile_licence({ licence: link })}>
		{#if terms.url}
			<a href={terms.url} rel="external license noopener noreferrer">{terms.shortName}</a>
		{:else}
			{terms.shortName}
		{/if}
	</InlineMessage>
	{m.article_licence_media()}
</p>

<style>
	.licence {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
		overflow-wrap: anywhere;
	}
</style>
