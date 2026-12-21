<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { getContentDirection } from '#lib/features/documents/content-language.ts';
	import { m } from '#lib/paraglide/messages.js';
	import type { Change } from './api.ts';
	import { describeAction, describeElement, describeSectionTitle, listExcerpts } from './labels.ts';
	import TextRun from './TextRun.svelte';

	interface Props {
		change: Change | undefined;
		language: string;
	}

	let { change, language }: Props = $props();

	const excerpts = $derived(change ? listExcerpts(change) : []);
</script>

{#if change}
	<span class="name">{describeElement(change)} {describeAction(change)}</span>
	{#if change.section}
		<span class="section">
			{m.comparison_revert_section({ section: describeSectionTitle(change.section.title) })}
		</span>
	{/if}
	{#if excerpts.length > 0}
		<span class="excerpt" lang={language} dir={getContentDirection(language)}>
			{#each excerpts as { operation, text }, index (index)}{index > 0 ? ' ' : ''}<TextRun
					{operation}
				>
					{text}
				</TextRun>{/each}
		</span>
	{/if}
{:else}
	<span class="name">{m.comparison_revert_unlisted()}</span>
{/if}

<style>
	.name {
		font-weight: var(--font-weight-medium);
	}

	.section,
	.excerpt {
		display: block;
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
		overflow-wrap: anywhere;
	}
</style>
