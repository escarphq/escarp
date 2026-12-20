<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolveArticlePath } from '#lib/features/articles/address.ts';
	import { describeLanguage } from '../drafts/languages.ts';
	import { describeAddressChangeFailure } from '../drafts/messages.ts';
	import { describeArticleUrl } from '#lib/features/articles/article-reference.ts';
	import type { PublishedAddress } from '../session/published-address.svelte.ts';
	import type { AddressChangeForm } from './address-change-form.svelte.ts';

	interface Props {
		form: AddressChangeForm;
		address: PublishedAddress;
	}

	let { form, address }: Props = $props();
</script>

{#if form.isTaken}
	<p class="notice" role="alert">
		Nothing was changed, because another article in {describeLanguage(form.language)} uses this address
		or used it before. Enter a different address for this article.
	</p>
{:else if form.outcome?.kind === 'language-conflict'}
	<p class="notice" role="alert">
		The language was changed to {describeLanguage(address.language)} in the meantime. Your change was
		not made. Check whether it is still needed.
	</p>
{:else if form.outcome?.kind === 'slug-conflict'}
	<p class="notice" role="alert">
		The address was changed to {describeArticleUrl(address.language, address.slug)} in the meantime. Your
		change was not made. Check whether it is still needed.
	</p>
{:else if form.outcome?.kind === 'translation-exists'}
	<p class="notice" role="alert">
		Nothing was changed, because this article already has
		<a href={resolveArticlePath({ slug: form.outcome.articleId })} target="_blank">
			a version in that language
		</a>.
	</p>
{:else if form.outcome?.kind === 'unconfirmed'}
	<p class="notice" role="alert">
		The connection was interrupted, so it is unclear whether the change was made. Try again to find
		out. It is not made twice.
	</p>
{:else if form.outcome?.kind === 'failed'}
	<p class="notice" role="alert">
		Nothing was changed. {describeAddressChangeFailure(form.outcome.failure)}
	</p>
{/if}

<style>
	.notice {
		padding: var(--studio-gap-4) var(--studio-gap-5);
		border-inline-start: var(--studio-indicator-width) solid var(--studio-warning);
		background-color: var(--studio-raised);
		overflow-wrap: anywhere;
	}

	.notice a {
		color: var(--studio-accent-text);
	}
</style>
