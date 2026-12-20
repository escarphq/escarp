<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import HistoryPage from '#lib/features/articles/HistoryPage.svelte';
	import LanguageHistory from '#lib/features/articles/LanguageHistory.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();
</script>

<HistoryPage
	slug={data.slug}
	articleTitle={data.title}
	language={data.language}
	pageTitle={m.language_history_title({ title: data.title })}
	canonicalPath={resolve('/articles/[slug]/history/language', { slug: data.slug })}
	heading={m.language_history()}
	explanation={m.language_history_explanation()}
>
	<LanguageHistory slug={data.slug} page={data.page} isFirstPage={data.isFirstPage} />
	<p>
		<a href={resolve('/articles/[slug]/history', { slug: data.slug })}>
			{m.language_history_back()}
		</a>
	</p>
</HistoryPage>

<style>
	p {
		font-size: var(--font-size-sm);
	}
</style>
