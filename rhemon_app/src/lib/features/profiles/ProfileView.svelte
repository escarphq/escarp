<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import '#lib/features/reader/classic-edition.css';
	import type { Snippet } from 'svelte';
	import { hasDesignedLayout } from '#lib/features/documents/layout.ts';
	import { buildDocumentTree } from '#lib/features/documents/tree.ts';
	import type { ArticleDocument as ProfileDocument } from '#lib/features/documents/types.ts';
	import type { FormulaResolver } from '#lib/features/formulas/math-tree.ts';
	import ArticleDocument from '#lib/features/reader/ArticleDocument.svelte';
	import type { MediaProblemResolver, MediaResolver } from '#lib/features/reader/media.ts';
	import ReaderViewToggle from '#lib/features/reader/ReaderViewToggle.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import type { PublicProfile } from './api.ts';
	import ProfileHeader from './ProfileHeader.svelte';

	interface Props {
		profile: PublicProfile;
		document: ProfileDocument | null;
		language?: string;
		resolveMedia: MediaResolver;
		describeMediaProblem?: MediaProblemResolver;
		resolveFormula?: FormulaResolver;
		actions?: Snippet;
	}

	let {
		profile,
		document,
		language = '',
		resolveMedia,
		describeMediaProblem,
		resolveFormula,
		actions
	}: Props = $props();

	let readerView = $state(false);

	const designed = $derived(
		document !== null && hasDesignedLayout(document, buildDocumentTree(document))
	);
	const showsDesign = $derived(designed && !readerView);
</script>

<div class="profile-view">
	<ProfileHeader {profile} introducesDocument={document !== null} {actions} />
	{#if document}
		<section
			class={['content', { tooled: designed }]}
			aria-label={m.profile_document_label({ name: profile.displayName })}
		>
			{#if designed}
				<div class="tools"><ReaderViewToggle bind:pressed={readerView} /></div>
			{/if}
			<div class={{ design: showsDesign }}>
				<ArticleDocument
					{document}
					{language}
					{resolveMedia}
					{describeMediaProblem}
					{resolveFormula}
					{readerView}
					edition={showsDesign ? undefined : 'classic'}
				/>
			</div>
		</section>
	{/if}
</div>

<style>
	.profile-view,
	.content {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: var(--space-5);
	}

	.content {
		padding-block-start: var(--space-5);
		border-block-start: var(--border-width-thin) solid var(--color-rule);
	}

	.design {
		--radius-sm: 0.25rem;
		--radius-md: 0.5rem;
		--radius-lg: 1rem;
	}

	.content :global(.article-document[data-edition='classic'] .table-of-contents) {
		padding-block-start: 0;
		border-block-start: 0;
	}

	.tooled {
		gap: var(--space-4);
		padding-block-start: var(--space-2);
	}

	.tools {
		justify-self: end;
	}
</style>
