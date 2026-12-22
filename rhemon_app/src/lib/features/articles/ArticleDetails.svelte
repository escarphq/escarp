<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { getContentDirection } from '#lib/features/documents/content-language.ts';
	import { m } from '#lib/paraglide/messages.js';
	import {
		resolveArticlePath,
		resolveHistoryPath,
		resolveLanguageVersionsPath,
		resolveRevisionPath
	} from './address.ts';
	import type { PublishedArticle } from './api.ts';
	import { DIRECT_VERSION_LIMIT, type NamedVersion } from './language-versions.ts';
	import LastEdit from './LastEdit.svelte';
	import { describeTextKind } from './text-kind.ts';

	interface Props {
		article: PublishedArticle;
		versions: readonly NamedVersion[];
	}

	let { article, versions }: Props = $props();

	const id = $props.id();

	const direct = $derived(versions.slice(0, DIRECT_VERSION_LIMIT));
</script>

<aside class="article-details" aria-label={m.article_details_title()}>
	{#if article.language}
		<div class="group">
			<p id="{id}-languages" class="label">{m.article_details_languages()}</p>
			<ul aria-labelledby="{id}-languages">
				{#each direct as version (version.articleId)}
					{@const direction = getContentDirection(version.language)}
					<li>
						{#if version.articleId === article.id}
							<span class="current" lang={version.language} dir={direction}>{version.ownName}</span>
						{:else}
							<a
								href={resolveArticlePath(version)}
								hreflang={version.language}
								lang={version.language}
								dir={direction}
								title={version.localName}
							>
								{version.ownName}
							</a>
						{/if}
					</li>
				{/each}
				{#if versions.length > direct.length}
					<li>
						<a href={resolveLanguageVersionsPath(article)}>
							{m.article_versions_all({ count: versions.length })}
						</a>
					</li>
				{/if}
			</ul>
		</div>
	{/if}
	<div class="group">
		<p id="{id}-article" class="label">{m.article_details_title()}</p>
		<ul aria-labelledby="{id}-article">
			{#if article.textKind}
				<li>{m.text_kind_label()} {describeTextKind(article.textKind)}</li>
			{/if}
			<li><LastEdit revision={article.revision} /></li>
			<li><a href={resolveHistoryPath(article)}>{m.article_view_history()}</a></li>
			<li>
				<a href={resolveRevisionPath(article, article.revision.id)}>{m.article_permanent_link()}</a>
			</li>
		</ul>
	</div>
</aside>

<style>
	.article-details {
		display: grid;
		gap: var(--space-5);
		font-size: var(--font-size-meta);
		line-height: var(--line-height-snug);
	}

	.group {
		display: grid;
		gap: var(--space-1);
		padding-block-start: var(--space-2);
		border-block-start: var(--border-width-thin) solid var(--color-border);
	}

	.label {
		color: var(--color-text-muted);
		font-weight: var(--font-weight-medium);
	}

	ul {
		padding: 0;
		list-style: none;
	}

	li {
		padding-block: var(--space-1);
		overflow-wrap: anywhere;
	}

	.current {
		font-weight: var(--font-weight-semibold);
	}

	a {
		text-decoration: none;
	}

	a:hover {
		text-decoration: underline;
	}
</style>
