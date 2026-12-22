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
	import { getLocale } from '#lib/paraglide/runtime.js';
	import type { Change } from './api.ts';
	import { toAddressChangeText, toArticleVersion } from './details.ts';
	import { describeChangeKind } from './kinds.ts';

	interface Props {
		change: Change;
		showsActor?: boolean;
		repeatsArticle?: boolean;
	}

	let { change, showsActor = true, repeatsArticle = false }: Props = $props();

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
	<p class="article">
		<a
			class={['title', { repeated: repeatsArticle }]}
			href={resolveArticlePath(article)}
			lang={titleMissing ? undefined : article.language}
			dir={titleMissing ? undefined : direction}
		>
			{title}
		</a>
		{#if article.language && article.language !== getLocale()}
			<span class="language">{formatLanguageName(article.language)}</span>
		{/if}
	</p>
	<p class="act">
		<span class="kind">{describeChangeKind(change.kind)}</span>
		{#if showsActor}
			<span class="actor">
				{#if change.actor}
					<ProfileLink username={change.actor.username} kind={change.actor.kind} />
				{:else}
					{m.changes_unknown_account()}
				{/if}
			</span>
		{/if}
	</p>
	<div class="notes">
		{#if revision?.summaryRedacted}
			<p class="note removed">{m.revision_summary_removed()}</p>
		{:else if revision?.summary}
			<p class="note" lang={article.language} dir={direction}>{revision.summary}</p>
		{/if}
		{#if revision?.restoredFromRevisionId}
			<p class="note">
				<a href={resolveRevisionPath(article, revision.restoredFromRevisionId)}>
					{m.changes_restored_from()}
				</a>
			</p>
		{/if}
		{#if revision?.revertedRevisionId}
			<p class="note">
				<a href={resolveRevisionPath(article, revision.revertedRevisionId)}>
					{m.changes_reverted()}
				</a>
			</p>
		{/if}
		{#if revision?.translationSource}
			{@const source = revision.translationSource}
			<p class="note">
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
			<p class="note">
				<InlineMessage
					message={(previous: string, kind: string) => m.text_kind_changed({ previous, kind })}
				>
					<strong>{describeTextKind(previousKind)}</strong>
					{#snippet second()}<strong>{describeTextKind(currentKind)}</strong>{/snippet}
				</InlineMessage>
			</p>
		{:else if details?.type === 'translation'}
			{@const linked = details.linkedArticle}
			<p class="note">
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
	</div>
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

<style>
	.entry {
		display: grid;
		grid-template-columns: subgrid;
		grid-column: 1 / -1;
		align-items: baseline;
		font-size: var(--font-size-sm);
		line-height: var(--space-5);
		overflow-wrap: anywhere;
	}

	.entry > * {
		min-inline-size: 0;
	}

	.time {
		grid-column: time;
		color: var(--color-text-muted);
	}

	.article {
		grid-column: article / -1;
	}

	.entry :global(a) {
		text-decoration: none;
	}

	.entry :global(a:hover) {
		text-decoration: underline;
	}

	.title {
		font-weight: var(--font-weight-medium);
	}

	.title:not(:last-child) {
		margin-inline-end: var(--space-2);
	}

	.repeated {
		color: var(--color-text-muted);
		font-weight: var(--font-weight-regular);
	}

	.language {
		color: var(--color-text-muted);
		font-size: var(--font-size-meta);
	}

	.act {
		grid-column: article;
	}

	.actor {
		color: var(--color-text-muted);
	}

	.act:not(:has(~ .links)) {
		grid-column: article / -1;
	}

	.kind:not(:last-child)::after {
		content: '·' / '';
		margin-inline-start: var(--space-1);
		color: var(--color-text-muted);
	}

	.links {
		display: flex;
		grid-row: 2;
		grid-column: links;
		gap: var(--space-3);
		font-size: var(--font-size-meta);
	}

	.notes {
		display: flex;
		flex-wrap: wrap;
		grid-column: article / -1;
		column-gap: var(--space-3);
		line-height: var(--line-height-normal);
	}

	.notes:empty {
		display: none;
	}

	.note {
		min-inline-size: 0;
		text-wrap: wrap;
	}

	.removed {
		color: var(--color-text-muted);
		font-style: italic;
	}

	strong {
		font-weight: var(--font-weight-semibold);
	}

	@container change-log (width < 21rem) {
		.act {
			grid-column: article / -1;
		}

		.links {
			grid-row: auto;
			grid-column: article / -1;
		}
	}

	@container change-log (34rem <= width < 56rem) {
		.article {
			grid-column: article;
		}

		.act,
		.act:not(:has(~ .links)) {
			grid-column: act;
		}

		.links {
			grid-row: 1;
		}
	}

	@container change-log (width >= 56rem) {
		.article {
			grid-column: article;
		}

		.act {
			display: contents;
		}

		.kind {
			grid-column: kind;
		}

		.actor {
			grid-column: actor;
		}

		.kind:not(:last-child)::after {
			content: none;
		}

		.notes {
			grid-column: notes;
		}

		.links {
			grid-row: auto;
			grid-column: links;
		}
	}
</style>
