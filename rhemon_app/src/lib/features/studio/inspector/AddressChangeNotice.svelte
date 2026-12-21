<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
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
		{m.studio_address_notice_taken({ language: describeLanguage(form.language) })}
	</p>
{:else if form.outcome?.kind === 'language-conflict'}
	<p class="notice" role="alert">
		{m.studio_address_notice_language_conflict({ language: describeLanguage(address.language) })}
	</p>
{:else if form.outcome?.kind === 'slug-conflict'}
	<p class="notice" role="alert">
		{m.studio_address_notice_slug_conflict({
			address: describeArticleUrl(address.language, address.slug)
		})}
	</p>
{:else if form.outcome?.kind === 'translation-exists'}
	<p class="notice" role="alert">
		{m.studio_address_notice_translation_exists()}
		<a href={resolveArticlePath({ slug: form.outcome.articleId })} target="_blank">
			{m.studio_address_notice_translation_link()}
		</a>.
	</p>
{:else if form.outcome?.kind === 'unconfirmed'}
	<p class="notice" role="alert">
		{m.studio_address_notice_unconfirmed()}
	</p>
{:else if form.outcome?.kind === 'failed'}
	<p class="notice" role="alert">
		{m.studio_address_notice_failed({
			message: describeAddressChangeFailure(form.outcome.failure)
		})}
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
