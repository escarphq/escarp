<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { getContentDirection } from '#lib/features/documents/content-language.ts';
	import { m } from '#lib/paraglide/messages.js';
	import type { ContentsEntry } from './contents.ts';

	interface Props {
		entries: ContentsEntry[];
		collapsible?: boolean;
	}

	const READING_LINE = 0.3;

	let { entries, collapsible = false }: Props = $props();

	let activeId = $state<string>();

	const headingIds = $derived(
		entries.flatMap(({ id, subentries = [] }) => [id, ...subentries.map((entry) => entry.id)])
	);

	$effect(() => {
		if (collapsible) return;
		const headings = headingIds.flatMap((id) => document.getElementById(id) ?? []);
		const observer = new IntersectionObserver(
			() => {
				const readingLine = innerHeight * READING_LINE;
				activeId = headings.findLast(
					(heading) => heading.getBoundingClientRect().top <= readingLine
				)?.id;
			},
			{ rootMargin: `0px 0px -${(1 - READING_LINE) * 100}% 0px` }
		);
		for (const heading of headings) observer.observe(heading);
		return () => observer.disconnect();
	});
</script>

{#snippet list(items: ContentsEntry[])}
	<ol>
		{#each items as { id, title, language, subentries } (id)}
			<li>
				<a
					href="#{id}"
					lang={language}
					dir={getContentDirection(language)}
					class={{ active: id === activeId }}
					aria-current={id === activeId ? 'location' : undefined}
				>
					{title}
				</a>
				{#if subentries}{@render list(subentries)}{/if}
			</li>
		{/each}
	</ol>
{/snippet}

{#if collapsible}
	<details class="collapsible-contents">
		<summary>{m.reader_contents()}</summary>
		<nav aria-label={m.reader_contents()}>{@render list(entries)}</nav>
	</details>
{:else}
	<nav class="table-of-contents" aria-labelledby="contents-label">
		<p id="contents-label" class="label">{m.reader_contents()}</p>
		{@render list(entries)}
	</nav>
{/if}

<style>
	.table-of-contents {
		display: grid;
		gap: var(--space-2);
		font-size: var(--font-size-sm);
	}

	.label {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
		font-weight: var(--font-weight-semibold);
	}

	ol {
		display: grid;
		padding: 0;
		list-style: none;
		border-inline-start: var(--border-width-thin) solid var(--color-border);
	}

	a {
		display: block;
		margin-inline-start: calc(-1 * var(--border-width-thin));
		padding: var(--space-1) var(--space-3);
		border-inline-start: var(--border-width-thick) solid transparent;
		color: var(--color-text-muted);
		text-decoration: none;
		transition:
			color var(--duration-fast) var(--easing-standard),
			border-color var(--duration-fast) var(--easing-standard);
	}

	a:hover {
		color: var(--color-text);
	}

	a.active {
		border-inline-start-color: var(--color-brand-text);
		color: var(--color-text);
		font-weight: var(--font-weight-medium);
	}
</style>
