<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { getContentDirection } from '#lib/features/documents/content-language.ts';
	import { m } from '#lib/paraglide/messages.js';
	import type { SectionReference } from './api.ts';

	interface Props {
		section: SectionReference | null;
		language: string;
	}

	let { section, language }: Props = $props();
</script>

{#if section === null}
	{m.comparison_section_start()}
{:else if section.title.trim() === ''}
	{m.comparison_section_untitled()}
{:else}
	<span lang={language} dir={getContentDirection(language)}>{section.title}</span>
{/if}

<style>
	span {
		min-inline-size: 0;
	}
</style>
