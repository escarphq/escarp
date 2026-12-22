<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import SimplePage from '#lib/features/simple-editor/SimplePage.svelte';
	import { toEditPath } from '#lib/features/studio/studio-route.ts';
	import TranslationForm from '#lib/features/studio/translations/TranslationForm.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();
</script>

<svelte:head>
	<title>{m.studio_command_create_translation()} · Rhemon</title>
</svelte:head>

<SimplePage>
	<h1>{m.studio_command_create_translation()}</h1>
	{#key data}
		<TranslationForm
			articleId={data.articleId}
			initialLanguage={data.language}
			onopen={(path: string) => {
				// eslint-disable-next-line svelte/no-navigation-without-resolve
				void goto(toEditPath(path));
			}}
			onsetlanguage={() => void goto(resolve('/studio/[article]', { article: data.articleId }))}
		/>
	{/key}
</SimplePage>
