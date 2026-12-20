<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import {
		resolveHistoryPath,
		resolveLanguageHistoryPath
	} from '#lib/features/articles/address.ts';
	import HistoryPage from '#lib/features/articles/HistoryPage.svelte';
	import LanguageHistory from '#lib/features/articles/LanguageHistory.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();
</script>

<HistoryPage
	article={data.article}
	pageTitle={m.language_history_title({ title: data.article.title })}
	canonicalPath={resolveLanguageHistoryPath(data.article)}
	heading={m.language_history()}
	explanation={m.language_history_explanation()}
>
	<LanguageHistory address={data.article} page={data.page} isFirstPage={data.isFirstPage} />
	<p>
		<a href={resolveHistoryPath(data.article)}>
			{m.language_history_back()}
		</a>
	</p>
</HistoryPage>

<style>
	p {
		font-size: var(--font-size-sm);
	}
</style>
