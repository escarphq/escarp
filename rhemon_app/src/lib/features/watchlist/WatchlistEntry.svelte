<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import {
		resolveArticlePath,
		resolveDiscussionPath,
		resolveHistoryPath
	} from '#lib/features/articles/address.ts';
	import { formatRevisionTimestamp } from '#lib/features/articles/format.ts';
	import { displayArticleTitle, isTitleMissing } from '#lib/features/articles/title.ts';
	import { focusElement } from '#lib/features/auth/focus.ts';
	import FormAlert from '#lib/features/auth/FormAlert.svelte';
	import { getContentDirection } from '#lib/features/documents/content-language.ts';
	import { formatLanguageName } from '#lib/features/documents/language-name.ts';
	import InlineMessage from '#lib/i18n/InlineMessage.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { getLocale } from '#lib/paraglide/runtime.js';
	import {
		describeWatchlistFailure,
		unwatchArticle,
		watchArticle,
		type WatchedArticle
	} from './api.ts';

	interface Props {
		entry: WatchedArticle;
	}

	let { entry }: Props = $props();

	const labelId = $props.id();

	let button = $state<HTMLButtonElement>();
	let removed = $state(false);
	let pending = $state(false);
	let failure = $state<string | null>(null);

	const { article } = $derived(entry);
	const titleMissing = $derived(isTitleMissing(article.title));
	const language = $derived(titleMissing ? undefined : article.language);
	const direction = $derived(titleMissing ? undefined : getContentDirection(article.language));

	async function toggleRemoval() {
		if (pending) return;
		pending = true;
		failure = null;
		const result = await (removed ? watchArticle(article.id) : unwatchArticle(article.id));
		pending = false;
		if (!result.ok) {
			failure = describeWatchlistFailure(result.failure);
			return;
		}
		removed = !removed;
		await focusElement(() => button);
	}
</script>

{#snippet toggleButton(label: string)}
	<button
		bind:this={button}
		type="button"
		aria-describedby={labelId}
		aria-disabled={pending ? 'true' : undefined}
		onclick={toggleRemoval}
	>
		{label}
	</button>
{/snippet}

<div class={['entry', { removed }]}>
	{#if removed}
		<div class="actions">
			<p id={labelId} class="muted">
				<InlineMessage message={(title: string) => m.watchlist_removed({ article: title })}>
					<bdi lang={language} dir={direction}>{displayArticleTitle(article.title)}</bdi>
				</InlineMessage>
			</p>
			{@render toggleButton(m.watchlist_undo())}
		</div>
	{:else}
		<p class="article">
			<a
				id={labelId}
				class="title"
				href={resolveArticlePath(article)}
				lang={language}
				dir={direction}
			>
				{displayArticleTitle(article.title)}
			</a>
			{#if article.language && article.language !== getLocale()}
				<span class="language">{formatLanguageName(article.language)}</span>
			{/if}
		</p>
		<p class="changed">
			<InlineMessage message={(date: string) => m.watchlist_last_changed({ date })}>
				<time datetime={entry.lastChangedAt}>{formatRevisionTimestamp(entry.lastChangedAt)}</time>
			</InlineMessage>
		</p>
		<div class="actions">
			<a href={resolveHistoryPath(article)} aria-describedby={labelId}>
				{m.article_tab_history()}
			</a>
			<a href={resolveDiscussionPath(article)} aria-describedby={labelId}>
				{m.article_tab_discussion()}
			</a>
			{@render toggleButton(m.watchlist_remove())}
		</div>
	{/if}
	{#if failure}
		<div class="failure">
			<FormAlert title={m.watchlist_change_failed()} message={failure} />
		</div>
	{/if}
</div>

<style>
	.entry {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		column-gap: var(--space-5);
		align-items: baseline;
		font-size: var(--font-size-sm);
		overflow-wrap: anywhere;
	}

	.article {
		display: flex;
		flex-wrap: wrap;
		align-items: baseline;
		column-gap: var(--space-2);
	}

	.title {
		font-weight: var(--font-weight-medium);
		text-decoration: none;
	}

	.title:hover {
		text-decoration: underline;
	}

	.language,
	.changed {
		color: var(--color-text-muted);
		font-size: var(--font-size-meta);
	}

	.muted {
		color: var(--color-text-muted);
	}

	.actions {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		column-gap: var(--space-4);
		font-size: var(--font-size-meta);
	}

	.actions a,
	.actions button {
		display: inline-flex;
		align-items: center;
		min-block-size: var(--space-5);
		color: var(--color-accent);
		text-decoration: none;
	}

	.actions button {
		padding: 0;
		border: 0;
		background: none;
		cursor: pointer;
	}

	.actions a:hover,
	.actions button:hover {
		color: var(--color-accent-hover);
		text-decoration: underline;
		text-underline-offset: 0.15em;
	}

	.actions button[aria-disabled='true'] {
		cursor: progress;
	}

	.failure {
		grid-column: 1 / -1;
		padding-block: var(--space-2);
	}

	@container watchlist (width >= 48rem) {
		.entry:not(.removed) {
			grid-template-columns: minmax(0, 1fr) 22rem max-content;
		}
	}
</style>
