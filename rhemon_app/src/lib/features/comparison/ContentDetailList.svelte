<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import {
		listSourceTitles,
		type CitedSource,
		type ContentDetails,
		type SourceTitles
	} from './content-details.ts';

	interface Props {
		details: ContentDetails;
		sourceTitles: SourceTitles;
	}

	let { details, sourceTitles }: Props = $props();

	const statements = $derived([
		...(details.imageReplaced ? [m.comparison_image_replaced()] : []),
		...(details.altChanged ? [m.comparison_alt_changed()] : []),
		...(details.captionChanged && !details.onlyFormatting ? [m.comparison_caption_changed()] : []),
		...describeCitations(details.addedCitations, (count) =>
			m.comparison_citations_added({ count })
		),
		...describeCitations(details.removedCitations, (count) =>
			m.comparison_citations_removed({ count })
		),
		...(details.onlyFormatting ? [m.comparison_only_formatting()] : []),
		...(details.onlyOther ? [m.comparison_only_other()] : [])
	]);
	const links = $derived([
		...details.addedLinks.map((href) => ({ label: m.comparison_link_added(), href })),
		...details.removedLinks.map((href) => ({ label: m.comparison_link_removed(), href }))
	]);

	function describeCitations(
		citations: readonly CitedSource[],
		describe: (count: number) => string
	): string[] {
		if (citations.length === 0) return [];
		const titles = listSourceTitles(citations, sourceTitles);
		const statement = describe(citations.length);
		return [titles.length > 0 ? `${statement}: ${titles.join('; ')}` : statement];
	}
</script>

{#if statements.length > 0 || links.length > 0}
	<ul>
		{#each statements as statement, index (index)}
			<li>{statement}</li>
		{/each}
		{#each links as link, index (index)}
			<li>{link.label}: <bdi dir="ltr">{link.href}</bdi></li>
		{/each}
	</ul>
{/if}

<style>
	ul {
		display: grid;
		gap: var(--space-1);
		padding-inline-start: var(--space-4);
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	li {
		overflow-wrap: anywhere;
	}
</style>
