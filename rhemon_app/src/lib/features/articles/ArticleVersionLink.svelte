<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { getContentDirection } from '#lib/features/documents/content-language.ts';
	import { formatLanguageName } from '#lib/features/documents/language-name.ts';
	import InlineMessage from '#lib/i18n/InlineMessage.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { resolveArticlePath } from './address.ts';
	import type { ArticleVersion } from './api.ts';

	interface Props {
		version: ArticleVersion;
	}

	let { version }: Props = $props();
</script>

<a href={resolveArticlePath(version)}>
	<InlineMessage
		message={(title: string) =>
			m.language_history_version({ title, language: formatLanguageName(version.language) })}
	>
		<bdi lang={version.language} dir={getContentDirection(version.language)}>{version.title}</bdi>
	</InlineMessage>
</a>

<style>
	a {
		overflow-wrap: anywhere;
	}
</style>
