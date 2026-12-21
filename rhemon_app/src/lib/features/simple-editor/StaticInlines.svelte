<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { listKnownMarks } from '#lib/features/documents/content.ts';
	import type { KnownMark, SimpleMarkType } from '#lib/features/documents/types.ts';
	import type { CitationLabeler } from '#lib/features/studio/text/convert.ts';
	import { m } from '#lib/paraglide/messages.js';

	interface Props {
		content: unknown;
		labelCitation: CitationLabeler;
	}

	const MARK_ELEMENTS: Readonly<Record<SimpleMarkType, string>> = {
		emphasis: 'em',
		strong: 'strong',
		code: 'code',
		subscript: 'sub',
		superscript: 'sup'
	};
	const UNKNOWN_CITATION = '?';

	let { content, labelCitation }: Props = $props();

	const inlines = $derived(
		(Array.isArray(content) ? content : []).filter(
			(inline): inline is Record<string, unknown> => typeof inline === 'object' && inline !== null
		)
	);
</script>

{#snippet marked(text: string, marks: KnownMark[])}
	{@const [mark, ...inner] = marks}
	{#if mark === undefined}{text}{:else if mark.type === 'link'}<span class="static-link">
			{@render marked(text, inner)}
		</span>{:else}<svelte:element this={MARK_ELEMENTS[mark.type]}>
			{@render marked(text, inner)}
		</svelte:element>{/if}
{/snippet}

{#each inlines as inline, index (index)}{#if inline.type === 'text'}{@render marked(
			typeof inline.text === 'string' ? inline.text : '',
			listKnownMarks(inline.marks)
		)}{:else if inline.type === 'citation'}<sup class="studio-citation">
			[{labelCitation(inline) || UNKNOWN_CITATION}]
		</sup>{:else if inline.type === 'redaction'}<span class="studio-redaction">
			{m.studio_element_redacted()}
		</span>{:else}<span class="studio-opaque-inline" title={m.studio_text_opaque_label()}>
			<span aria-hidden="true">◆</span><span class="visually-hidden">
				{m.studio_text_opaque_label()}
			</span>
		</span>{/if}{/each}
