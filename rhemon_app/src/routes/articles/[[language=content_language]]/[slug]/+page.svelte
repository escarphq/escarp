<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { RHEMON_STUDIO_ENABLED } from '$app/env/public';
	import PageFrame from '#lib/components/encyclopedia/PageFrame.svelte';
	import Notice from '#lib/components/ui/Notice.svelte';
	import {
		resolveArticlePath,
		resolveHistoryPath,
		resolveRevisionPath
	} from '#lib/features/articles/address.ts';
	import ArticleDetails from '#lib/features/articles/ArticleDetails.svelte';
	import ArticleHead from '#lib/features/articles/ArticleHead.svelte';
	import ArticleLicence from '#lib/features/articles/ArticleLicence.svelte';
	import ArticleOrigin from '#lib/features/articles/ArticleOrigin.svelte';
	import ArticleLanguageMenu from '#lib/features/articles/ArticleLanguageMenu.svelte';
	import ArticleReader from '#lib/features/articles/ArticleReader.svelte';
	import {
		findInterfaceVersion,
		nameVersion,
		orderVersions
	} from '#lib/features/articles/language-versions.ts';
	import { describeArticle } from '#lib/features/articles/metadata.ts';
	import LastEdit from '#lib/features/articles/LastEdit.svelte';
	import { displayArticleTitle } from '#lib/features/articles/title.ts';
	import MissingLanguageNotice from '#lib/features/articles/MissingLanguageNotice.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { getLocale } from '#lib/paraglide/runtime.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	const locale = getLocale();
	const article = $derived(data.article);
	const title = $derived(displayArticleTitle(article.title));
	const versions = $derived(
		orderVersions(
			(data.versions ?? [{ articleId: article.id, ...article }]).map(nameVersion),
			article.id,
			locale
		)
	);
	const current = $derived(versions.find(({ articleId }) => articleId === article.id));
	const missesLocale = $derived(
		data.versions !== null && findInterfaceVersion(versions, locale) === undefined
	);
	const translatable = RHEMON_STUDIO_ENABLED;
	const alternates = $derived(
		(data.versions ?? []).map((version) => ({
			language: version.language,
			path: resolveArticlePath(version)
		}))
	);
</script>

<ArticleHead
	{title}
	description={describeArticle(article.document)}
	canonicalPath={resolveArticlePath(article)}
	indexable={!article.titleRedacted}
	{alternates}
/>

<PageFrame {title} flush>
	<ArticleReader
		{article}
		media={data.media}
		formulas={data.formulas}
		active="article"
		languages={article.language && current ? languages : undefined}
		notice={article.revision.redactedAt || (article.language && missesLocale) ? notices : undefined}
	>
		{#snippet about()}
			<ArticleDetails {article} {versions} />
		{/snippet}
		{#snippet footer()}
			<p class="edit-line">
				<LastEdit revision={article.revision} />
				<a href={resolveHistoryPath(article)}>{m.article_view_history()}</a>
				<span aria-hidden="true">·</span>
				<a href={resolveRevisionPath(article, article.revision.id)}>{m.article_permanent_link()}</a>
			</p>
			{#if article.revision.licence}
				<ArticleLicence licence={article.revision.licence} address={article} scope="article" />
			{/if}
			{#if article.translationSource}
				<ArticleOrigin source={article.translationSource} />
			{/if}
		{/snippet}
	</ArticleReader>
</PageFrame>

{#snippet languages()}
	{#if current}
		<ArticleLanguageMenu {current} {versions} {translatable} />
	{/if}
{/snippet}

{#snippet notices()}
	{#if article.revision.redactedAt}
		<Notice title={m.revision_redacted()} />
	{/if}
	{#if article.language && missesLocale}
		<MissingLanguageNotice {locale} articleId={article.id} {translatable} />
	{/if}
{/snippet}

<style>
	.edit-line > a {
		white-space: nowrap;
	}
</style>
