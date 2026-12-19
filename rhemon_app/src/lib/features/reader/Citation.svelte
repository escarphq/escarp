<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { RenderableInline } from '#lib/features/documents/content.ts';
	import type { SourceId } from '#lib/features/documents/types.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { getLocale } from '#lib/paraglide/runtime.js';

	interface Props {
		citation: Extract<RenderableInline, { type: 'citation' }>;
		citationNumbers: ReadonlyMap<SourceId, number>;
	}

	let { citation, citationNumbers }: Props = $props();

	const references = $derived(
		citation.sources.flatMap((sourceId) => {
			const number = citationNumbers.get(sourceId);
			return number === undefined ? [] : [{ sourceId, number }];
		})
	);
</script>

{#if references.length > 0}&#8288;<sup class="citation">
		{#each references as { sourceId, number }, index (index)}<a
				href="#reference-{sourceId}"
				lang={getLocale()}
				aria-label={m.reader_reference({ number })}
			>
				[{number}]
			</a>{/each}{#if citation.locator}<span class="locator">: {citation.locator}</span>{/if}
	</sup>{/if}

<style>
	.citation {
		line-height: 0;
		white-space: nowrap;
	}

	a {
		margin-inline-start: 0.1em;
		font-family: var(--font-family-sans);
		font-size: var(--font-size-xs);
		text-decoration: none;
	}

	a:hover {
		text-decoration: underline;
	}

	.locator {
		color: var(--color-text-muted);
		font-family: var(--font-family-sans);
		font-size: var(--font-size-xs);
	}
</style>
