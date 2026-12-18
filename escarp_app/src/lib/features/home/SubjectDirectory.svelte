<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { resolveSubjectIcon } from '#lib/features/articles/subjects.ts';
	import type { SubjectGroup } from '#lib/features/articles/types.ts';
	import HomeSection from './HomeSection.svelte';

	interface Props {
		subjects: SubjectGroup[];
	}

	let { subjects }: Props = $props();

	function describeArticleCount(count: number): string {
		return count === 1 ? '1 article' : `${count} articles`;
	}
</script>

<HomeSection id="subjects" title="Browse by subject">
	{#if subjects.length > 0}
		<ul class="subjects">
			{#each subjects as group (group.subject)}
				{@const SubjectIcon = resolveSubjectIcon(group.subject)}
				<li class="subject">
					<h3><SubjectIcon class="subject-icon" aria-hidden="true" />{group.subject}</h3>
					<p class="count">{describeArticleCount(group.articles.length)}</p>
					<ul class="articles">
						{#each group.articles as article (article.slug)}
							<li>
								<a href={resolve('/articles/[slug]', { slug: article.slug })}>{article.title}</a>
							</li>
						{/each}
					</ul>
				</li>
			{/each}
		</ul>
	{:else}
		<p class="empty">No subjects yet.</p>
	{/if}
</HomeSection>

<style>
	.subjects {
		display: grid;
		grid-template-columns: repeat(auto-fit, minmax(min(100%, 9.5rem), 1fr));
		gap: var(--space-5) var(--space-6);
		padding: 0;
		list-style: none;
	}

	.subject {
		display: grid;
		align-content: start;
		gap: var(--space-1);
	}

	h3 {
		display: flex;
		align-items: center;
		gap: var(--space-2);
		font-size: var(--font-size-lg);
	}

	h3 :global(.subject-icon) {
		flex: none;
		inline-size: var(--size-icon);
		block-size: var(--size-icon);
		color: var(--color-brand-text);
	}

	.count {
		padding-inline-start: calc(var(--size-icon) + var(--space-2));
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	.articles {
		display: grid;
		gap: var(--space-1);
		margin-block-start: var(--space-2);
		padding: 0 0 0 calc(var(--size-icon) + var(--space-2));
		list-style: none;
	}

	.articles a {
		color: var(--color-text);
		text-decoration: none;
	}

	.articles a:hover {
		color: var(--color-accent);
		text-decoration: underline;
	}

	.empty {
		color: var(--color-text-muted);
	}
</style>
