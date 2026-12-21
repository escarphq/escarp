<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { formatLanguageName } from '#lib/features/documents/language-name.ts';
	import InlineMessage from '#lib/i18n/InlineMessage.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import type { AddressChange } from './api.ts';
	import ArticleAddressText from './ArticleAddressText.svelte';

	interface Props {
		change: Omit<AddressChange, 'id' | 'kind' | 'changedBy' | 'createdAt'>;
	}

	let { change }: Props = $props();
</script>

{#if change.previousLanguage !== change.language}
	<p>
		{#if change.previousLanguage}
			<InlineMessage
				message={(previous: string, language: string) => m.language_changed({ previous, language })}
			>
				<strong>{formatLanguageName(change.previousLanguage)}</strong>
				{#snippet second()}<strong>{formatLanguageName(change.language)}</strong>{/snippet}
			</InlineMessage>
		{:else}
			<InlineMessage message={(language: string) => m.language_set({ language })}>
				<strong>{formatLanguageName(change.language)}</strong>
			</InlineMessage>
		{/if}
	</p>
{/if}
{#if change.previousAddressRemoved || change.addressRemoved}
	<p>
		<InlineMessage
			message={(previous: string, address: string) => m.address_changed({ previous, address })}
		>
			{#if change.previousAddressRemoved}
				<em>{m.address_removed()}</em>
			{:else if change.previousSlug}
				<ArticleAddressText
					address={{ language: change.previousLanguage, slug: change.previousSlug }}
				/>
			{/if}
			{#snippet second()}
				{#if change.addressRemoved}
					<em>{m.address_removed()}</em>
				{:else if change.slug}
					<ArticleAddressText address={{ language: change.language, slug: change.slug }} />
				{/if}
			{/snippet}
		</InlineMessage>
	</p>
{:else if change.previousSlug && change.slug}
	{@const previous = { language: change.previousLanguage, slug: change.previousSlug }}
	{@const current = { language: change.language, slug: change.slug }}
	<p>
		<InlineMessage
			message={(previous: string, address: string) => m.address_changed({ previous, address })}
		>
			<ArticleAddressText address={previous} />
			{#snippet second()}<ArticleAddressText address={current} />{/snippet}
		</InlineMessage>
	</p>
{/if}
{#if change.reasonRedacted}
	<p class="reason"><em>{m.address_change_reason_removed()}</em></p>
{:else if change.reason}
	<p class="reason">
		<InlineMessage message={(reason: string) => m.address_change_reason({ reason })}>
			<bdi lang="">{change.reason}</bdi>
		</InlineMessage>
	</p>
{/if}

<style>
	p {
		font-size: var(--font-size-sm);
		line-height: var(--line-height-normal);
		overflow-wrap: anywhere;
	}

	strong {
		font-weight: var(--font-weight-semibold);
	}

	.reason {
		color: var(--color-text-muted);
	}
</style>
