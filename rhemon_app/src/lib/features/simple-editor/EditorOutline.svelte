<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { getContentDirection } from '#lib/features/documents/content-language.ts';
	import { toPlainText } from '#lib/features/documents/content.ts';
	import { m } from '#lib/paraglide/messages.js';
	import type { HeadingRow } from './outline.ts';
	import { getSimpleEditor } from './simple-editor.svelte.ts';

	const TITLE_LEVEL = 1;
	const READING_LINE = 0.3;

	const simple = getSimpleEditor();
	const { session } = simple;
	const labelId = $props.id();

	let activeId = $state<string>();

	const headings = $derived(
		simple.rows
			.filter((row): row is HeadingRow => row.kind === 'heading' && row.level > TITLE_LEVEL)
			.map(({ id, level }) => ({
				id,
				level,
				title: toPlainText(session.document.nodes[id].content).trim() || m.simple_heading_untitled()
			}))
	);
	const headingIds = $derived(headings.map(({ id }) => id).join(' '));

	$effect(() => {
		const { surface } = simple;
		if (!surface || headingIds === '') return;
		const rows = headingIds
			.split(' ')
			.flatMap((id) => surface.querySelector(`[data-row-key="${CSS.escape(id)}"]`) ?? []);
		const observer = new IntersectionObserver(
			() => {
				const readingLine = innerHeight * READING_LINE;
				const current = rows.findLast((row) => row.getBoundingClientRect().top <= readingLine);
				activeId = current instanceof HTMLElement ? current.dataset.rowKey : undefined;
			},
			{ rootMargin: `0px 0px -${(1 - READING_LINE) * 100}% 0px` }
		);
		for (const row of rows) observer.observe(row);
		return () => observer.disconnect();
	});
</script>

{#if headings.length > 0}
	<nav class="outline" aria-labelledby={labelId}>
		<p id={labelId} class="label">{m.reader_contents()}</p>
		<ol>
			{#each headings as { id, level, title } (id)}
				<li class={{ nested: level > TITLE_LEVEL + 1 }} style:--depth={level - TITLE_LEVEL - 1}>
					<button
						type="button"
						lang={session.language}
						dir={getContentDirection(session.language)}
						aria-current={id === activeId ? 'location' : undefined}
						onclick={() => void simple.reveal(id)}
					>
						{title}
					</button>
				</li>
			{/each}
		</ol>
	</nav>
{/if}

<style>
	.outline {
		padding-block-start: var(--space-2);
		border-block-start: var(--border-width-thin) solid var(--color-rule);
		font-size: var(--font-size-sm);
		line-height: var(--line-height-snug);
	}

	.label {
		margin-block-end: var(--space-1);
		color: var(--color-text-muted);
		font-size: var(--font-size-meta);
		font-weight: var(--font-weight-medium);
	}

	ol {
		margin: 0;
		padding: 0;
		list-style: none;
	}

	button {
		position: relative;
		inline-size: 100%;
		padding-block: var(--space-1);
		padding-inline-start: calc(var(--depth) * var(--space-3));
		overflow-wrap: anywhere;
		text-align: start;
	}

	.nested button:not([aria-current]) {
		color: var(--color-text-muted);
	}

	button:hover,
	.nested button:hover {
		color: var(--color-accent);
		text-decoration: underline;
	}

	button[aria-current] {
		font-weight: var(--font-weight-semibold);
	}

	button[aria-current]::before {
		position: absolute;
		inset-block: var(--space-1);
		inset-inline-start: calc(-1 * var(--space-3));
		border-inline-start: var(--border-width-thick) solid var(--color-place);
		content: '';
	}
</style>
