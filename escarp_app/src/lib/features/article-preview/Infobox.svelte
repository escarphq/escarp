<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import ArticleFigure from '#lib/features/articles/ArticleFigure.svelte';
	import type { ArticleImage } from '#lib/features/articles/types.ts';
	import type { PreviewFact } from './types.ts';

	interface Props {
		title: string;
		facts: PreviewFact[];
		image?: ArticleImage;
	}

	let { title, facts, image }: Props = $props();
</script>

<aside class="infobox" aria-labelledby="infobox-title">
	<h2 id="infobox-title">{title}</h2>
	{#if image}
		<ArticleFigure {image} priority />
	{/if}
	<table>
		<tbody>
			{#each facts as fact (fact.label)}
				<tr>
					<th scope="row">{fact.label}</th>
					<td>{fact.value}</td>
				</tr>
			{/each}
		</tbody>
	</table>
</aside>

<style>
	.infobox {
		display: grid;
		gap: var(--space-3);
		align-content: start;
		padding-block: var(--space-4);
		border-block: var(--border-width-thin) solid var(--color-border);
		font-size: var(--font-size-sm);
	}

	h2 {
		font-size: var(--font-size-lg);
	}

	table {
		inline-size: 100%;
		border-collapse: collapse;
	}

	tr + tr {
		border-block-start: var(--border-width-thin) solid var(--color-border);
	}

	th,
	td {
		padding-block: var(--space-2);
		text-align: start;
		vertical-align: top;
	}

	th {
		inline-size: 45%;
		padding-inline-end: var(--space-3);
		color: var(--color-text-muted);
		font-weight: var(--font-weight-medium);
	}
</style>
