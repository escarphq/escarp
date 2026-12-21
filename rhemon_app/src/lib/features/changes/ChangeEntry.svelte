<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import AddressChangeText from '#lib/features/articles/AddressChangeText.svelte';
	import {
		resolveArticlePath,
		resolveComparisonPath,
		resolveRevisionPath
	} from '#lib/features/articles/address.ts';
	import ArticleVersionLink from '#lib/features/articles/ArticleVersionLink.svelte';
	import { formatRevisionTime, formatRevisionTimestamp } from '#lib/features/articles/format.ts';
	import { describeTextKind } from '#lib/features/articles/text-kind.ts';
	import { displayArticleTitle, isTitleMissing } from '#lib/features/articles/title.ts';
	import { getContentDirection } from '#lib/features/documents/content-language.ts';
	import { formatLanguageName } from '#lib/features/documents/language-name.ts';
	import ProfileLink from '#lib/features/profiles/ProfileLink.svelte';
	import InlineMessage from '#lib/i18n/InlineMessage.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import type { Change } from './api.ts';
	import { toAddressChangeText, toArticleVersion } from './details.ts';
	import { describeChangeKind } from './kinds.ts';

	interface Props {
		change: Change;
		showsActor?: boolean;
	}

	let { change, showsActor = true }: Props = $props();

	const { article, revision, details } = $derived(change);
	const direction = $derived(getContentDirection(article.language));
	const titleMissing = $derived(isTitleMissing(article.title));
	const title = $derived(displayArticleTitle(article.title));
</script>

{#snippet context()}
	<span class="visually-hidden">{m.changes_context({ title })}</span>
{/snippet}

<div class="entry">
	<time class="time" datetime={change.createdAt} title={formatRevisionTimestamp(change.createdAt)}>
		{formatRevisionTime(change.createdAt)}
	</time>
	<div class="body">
		<p class="line">
			<a
				class="title"
				href={resolveArticlePath(article)}
				lang={titleMissing ? undefined : article.language}
				dir={titleMissing ? undefined : direction}
			>
				{title}
			</a>
			{#if article.language}
				<span class="language">{formatLanguageName(article.language)}</span>
			{/if}
			<span class="kind">{describeChangeKind(change.kind)}</span>
			{#if showsActor}
				<span class="actor">
					{#if change.actor}
						<InlineMessage message={(name: string) => m.revision_author({ author: name })}>
							<ProfileLink username={change.actor.username} />
						</InlineMessage>
					{:else}
						{m.changes_by_unknown()}
					{/if}
				</span>
			{/if}
		</p>
		{#if revision?.summaryRedacted}
			<p class="detail muted">{m.revision_summary_removed()}</p>
		{:else if revision?.summary}
			<p class="detail" lang={article.language} dir={direction}>{revision.summary}</p>
		{/if}
		{#if revision?.restoredFromRevisionId}
			<p class="detail">
				<a href={resolveRevisionPath(article, revision.restoredFromRevisionId)}>
					{m.changes_restored_from()}
				</a>
			</p>
		{/if}
		{#if revision?.revertedRevisionId}
			<p class="detail">
				<a href={resolveRevisionPath(article, revision.revertedRevisionId)}>
					{m.changes_reverted()}
				</a>
			</p>
		{/if}
		{#if revision?.translationSource}
			{@const source = revision.translationSource}
			<p class="detail">
				<a href={resolveRevisionPath({ slug: source.articleId }, source.revisionId)}>
					{m.changes_translated_from()}
				</a>
			</p>
		{/if}
		{#if details?.type === 'address'}
			<div class="address-change"><AddressChangeText change={toAddressChangeText(details)} /></div>
		{:else if details?.type === 'text_kind' && details.previousTextKind && details.textKind}
			{@const previousKind = details.previousTextKind}
			{@const currentKind = details.textKind}
			<p class="detail">
				<InlineMessage
					message={(previous: string, kind: string) => m.text_kind_changed({ previous, kind })}
				>
					<strong>{describeTextKind(previousKind)}</strong>
					{#snippet second()}<strong>{describeTextKind(currentKind)}</strong>{/snippet}
				</InlineMessage>
			</p>
		{:else if details?.type === 'translation'}
			{@const linked = details.linkedArticle}
			<p class="detail">
				{#if linked && change.kind === 'translation_unlinked'}
					<InlineMessage message={(other: string) => m.changes_unlinked_from({ article: other })}>
						<ArticleVersionLink version={toArticleVersion(linked)} />
					</InlineMessage>
				{:else if linked}
					<InlineMessage message={(other: string) => m.changes_linked_with({ article: other })}>
						<ArticleVersionLink version={toArticleVersion(linked)} />
					</InlineMessage>
				{:else if change.kind === 'translation_unlinked'}
					{m.changes_unlinked()}
				{/if}
			</p>
		{/if}
		{#if revision}
			<p class="links">
				<a href={resolveRevisionPath(article, revision.id)}>
					{m.changes_revision()}
					{@render context()}
				</a>
				{#if revision.parentId}
					<!-- eslint-disable-next-line svelte/no-navigation-without-resolve -->
					<a href={resolveComparisonPath(article, { to: revision.id })}>
						{m.changes_compare()}
						{@render context()}
					</a>
				{/if}
			</p>
		{/if}
	</div>
</div>

<style>
	.entry {
		display: grid;
		grid-template-columns: var(--size-change-time) minmax(0, 1fr);
		gap: var(--space-3);
	}

	.time {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
		font-variant-numeric: tabular-nums;
		line-height: var(--line-height-normal);
	}

	.body {
		display: grid;
		gap: var(--space-1);
		min-inline-size: 0;
	}

	.line {
		display: flex;
		flex-wrap: wrap;
		align-items: baseline;
		gap: var(--space-1) var(--space-3);
		overflow-wrap: anywhere;
	}

	.title {
		color: var(--color-text);
		font-weight: var(--font-weight-medium);
		text-decoration: none;
	}

	.title:hover {
		color: var(--color-accent);
		text-decoration: underline;
	}

	.language,
	.actor {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	.kind {
		padding-inline: var(--space-2);
		border: var(--border-width-thin) solid var(--color-border);
		border-radius: var(--radius-sm);
		font-size: var(--font-size-xs);
		font-weight: var(--font-weight-medium);
		line-height: var(--line-height-normal);
	}

	.detail,
	.links {
		font-size: var(--font-size-sm);
		line-height: var(--line-height-normal);
		overflow-wrap: anywhere;
	}

	.muted {
		color: var(--color-text-muted);
		font-style: italic;
	}

	.links {
		display: flex;
		flex-wrap: wrap;
		gap: var(--space-1) var(--space-4);
		font-weight: var(--font-weight-medium);
	}

	strong {
		font-weight: var(--font-weight-semibold);
	}
</style>
