<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import StudioPage from '#lib/features/studio/shell/StudioPage.svelte';
	import TranslationForm from '#lib/features/studio/translations/TranslationForm.svelte';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();
</script>

<svelte:head>
	<title>{m.studio_page_title_translate()}</title>
</svelte:head>

<StudioPage>
	<h1>{m.studio_command_create_translation()}</h1>
	{#key data}
		<TranslationForm
			articleId={data.articleId}
			initialLanguage={data.language}
			onopen={(path: string) => {
				// eslint-disable-next-line svelte/no-navigation-without-resolve
				void goto(path);
			}}
			onsetlanguage={() => void goto(resolve('/studio/[article]', { article: data.articleId }))}
		/>
	{/key}
</StudioPage>
