<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { displayArticleTitle, isTitleMissing } from '#lib/features/articles/title.ts';
	import { getContentDirection } from '#lib/features/documents/content-language.ts';

	interface Props {
		title: string;
		language: string;
	}

	let { title, language }: Props = $props();

	const missing = $derived(isTitleMissing(title));
</script>

<bdi
	lang={missing ? undefined : language}
	dir={missing ? undefined : getContentDirection(language)}
>
	{displayArticleTitle(title)}
</bdi>
