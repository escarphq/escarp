<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { resolveArticlePath } from '#lib/features/articles/address.ts';
	import { formatRevisionDay, formatRevisionTimestamp } from '#lib/features/articles/format.ts';
	import { displayArticleTitle, isTitleMissing } from '#lib/features/articles/title.ts';
	import type { Change } from '#lib/features/changes/api.ts';
	import { describeChangeKind } from '#lib/features/changes/kinds.ts';
	import { getContentDirection } from '#lib/features/documents/content-language.ts';
	import ProfileLink from '#lib/features/profiles/ProfileLink.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import HomeSection from './HomeSection.svelte';

	interface Props {
		changes: Change[];
		failed: boolean;
	}

	let { changes, failed }: Props = $props();
</script>

<HomeSection
	id="recent-changes"
	title={m.changes_title()}
	problem={failed ? m.home_changes_failed() : undefined}
	moreHref={resolve('/changes')}
	moreLabel={m.home_changes_more()}
	quiet
>
	{#if changes.length > 0}
		<ol>
			{#each changes as { id, kind, createdAt, article, actor } (id)}
				{@const titleMissing = isTitleMissing(article.title)}
				<li>
					<a
						class="title"
						href={resolveArticlePath(article)}
						lang={titleMissing ? undefined : article.language}
						dir={titleMissing ? undefined : getContentDirection(article.language)}
					>
						{displayArticleTitle(article.title)}
					</a>
					<span class="facts">
						{describeChangeKind(kind)}
						<span aria-hidden="true">·</span>
						{#if actor}
							<ProfileLink username={actor.username} kind={actor.kind} />
						{:else}
							{m.changes_unknown_account()}
						{/if}
						<span aria-hidden="true">·</span>
						<time datetime={createdAt} title={formatRevisionTimestamp(createdAt)}>
							{formatRevisionDay(createdAt)}
						</time>
					</span>
				</li>
			{/each}
		</ol>
	{:else}
		<p class="state">{m.changes_empty()}</p>
	{/if}
</HomeSection>

<style>
	ol {
		display: grid;
		gap: var(--space-1);
		margin: 0;
		padding: 0;
		list-style: none;
		font-size: var(--font-size-sm);
		line-height: var(--line-height-snug);
	}

	li {
		display: flex;
		flex-wrap: wrap;
		align-items: baseline;
		gap: 0 var(--space-2);
		padding-block: var(--space-1);
	}

	.title {
		font-weight: var(--font-weight-medium);
		text-decoration: none;
		overflow-wrap: anywhere;
	}

	.facts {
		color: var(--color-text-muted);
		font-size: var(--font-size-meta);
	}

	.title:hover,
	.facts :global(a:hover) {
		text-decoration: underline;
	}

	.facts :global(a) {
		text-decoration: none;
	}
</style>
