<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import { getLocale, getTextDirection } from '#lib/paraglide/runtime.js';
	import type { TextSegment } from './api.ts';
	import { listSourceTitles, type SourceTitles } from './content-details.ts';
	import TextRun from './TextRun.svelte';

	interface Props {
		segment: TextSegment;
		separated?: boolean;
		sourceTitles: SourceTitles;
	}

	let { segment, separated, sourceTitles }: Props = $props();

	const citation = $derived(segment.kind === 'citation' ? describeCitation(segment) : '');

	function describeCitation(cited: Extract<TextSegment, { kind: 'citation' }>): string {
		const details = [...listSourceTitles([cited], sourceTitles), cited.locator].filter(Boolean);
		return details.length > 0
			? m.comparison_citation_details({ details: details.join(', ') })
			: m.comparison_citation();
	}
</script>

<TextRun operation={segment.operation} {separated}>
	{#if segment.kind === 'text'}{segment.text}{:else if segment.kind === 'citation'}<span
			class="citation"
			lang={getLocale()}
			dir={getTextDirection()}
		>
			[{citation}]
		</span>{:else if segment.kind === 'math'}<code dir="ltr">{segment.tex}</code>{:else}<span
			class="redaction"
			lang={getLocale()}
			dir={getTextDirection()}
		>
			{m.reader_inline_removed()}
		</span>{/if}
</TextRun>

<style>
	.citation {
		color: var(--color-text-muted);
		font-size: var(--font-size-meta);
	}

	.redaction {
		color: var(--color-text-muted);
		font-style: italic;
	}
</style>
