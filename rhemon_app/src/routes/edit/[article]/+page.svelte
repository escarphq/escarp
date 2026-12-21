<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { displayArticleTitle } from '#lib/features/articles/title.ts';
	import { SIMPLE_HOST } from '#lib/features/simple-editor/simple-host.ts';
	import StudioLoader from '#lib/features/studio/StudioLoader.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();
</script>

<svelte:head>
	<title>{m.simple_page_title_article({ title: displayArticleTitle(data.article.title) })}</title>
</svelte:head>

{#key data.article.revision.id}
	<StudioLoader host={SIMPLE_HOST} target={{ kind: 'article', article: data.article }} />
{/key}
