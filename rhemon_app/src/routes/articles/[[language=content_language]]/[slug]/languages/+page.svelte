<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolveLanguageVersionsPath } from '#lib/features/articles/address.ts';
	import HistoryPage from '#lib/features/articles/HistoryPage.svelte';
	import LanguageVersions from '#lib/features/articles/LanguageVersions.svelte';
	import { displayArticleTitle } from '#lib/features/articles/title.ts';
	import { m } from '#lib/paraglide/messages.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();
</script>

<HistoryPage
	active={null}
	article={data.article}
	pageTitle={m.language_versions_title({ title: displayArticleTitle(data.article.title) })}
	canonicalPath={resolveLanguageVersionsPath(data.article)}
	heading={m.language_versions()}
	explanation={m.language_versions_explanation()}
>
	<LanguageVersions article={data.article} translations={data.translations} />
</HistoryPage>
