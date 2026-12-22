<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { listKnownInlines } from '#lib/features/documents/content.ts';
	import InlineFormulaMath from '#lib/features/formulas/InlineFormulaMath.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { getLocale, getTextDirection } from '#lib/paraglide/runtime.js';
	import type { KnownMark, SimpleMarkType } from '#lib/features/documents/types.ts';
	import Citation from './Citation.svelte';
	import type { RenderContext } from './context.ts';

	interface Props {
		content: unknown;
		context: RenderContext;
	}

	const MARK_ELEMENTS: Readonly<Record<SimpleMarkType, string>> = {
		emphasis: 'em',
		strong: 'strong',
		code: 'code',
		subscript: 'sub',
		superscript: 'sup'
	};

	let { content, context }: Props = $props();

	const inlines = $derived(listKnownInlines(content));
</script>

{#snippet markedText(text: string, marks: KnownMark[])}
	{@const [mark, ...innerMarks] = marks}
	{#if mark === undefined}{text}{:else if mark.type === 'link'}<a
			href={mark.href}
			rel="external nofollow ugc noopener"
		>
			{@render markedText(text, innerMarks)}
		</a>{:else}<svelte:element this={MARK_ELEMENTS[mark.type]}>
			{@render markedText(text, innerMarks)}
		</svelte:element>{/if}
{/snippet}

{#each inlines as inline, index (index)}{#if inline.type === 'text'}{@render markedText(
			inline.text,
			inline.marks
		)}{:else if inline.type === 'citation'}<Citation
			citation={inline}
			citationNumbers={context.citationNumbers}
		/>{:else if inline.type === 'math'}{@const formula = context.resolveFormula(
			inline.tex,
			'inline'
		)}{#if formula}<InlineFormulaMath {formula} alt={inline.alt} />{:else}<code
				dir="ltr"
				title={m.reader_formula_unrendered()}
			>
				{inline.tex}
			</code>{/if}{:else if inline.type === 'redaction'}<span
			class="removed"
			lang={getLocale()}
			dir={getTextDirection()}
		>
			{m.reader_inline_removed()}
		</span>{/if}{/each}

<style>
	.removed {
		color: var(--color-text-muted);
		font-style: italic;
	}
</style>
