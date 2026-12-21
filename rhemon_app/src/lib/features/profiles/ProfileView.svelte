<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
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
		sections?: Snippet;
	}

	let {
		profile,
		document,
		language = '',
		resolveMedia,
		describeMediaProblem,
		resolveFormula,
		actions,
		sections
	}: Props = $props();

	let readerView = $state(false);

	const designed = $derived(
		document !== null && hasDesignedLayout(document, buildDocumentTree(document))
	);
</script>

<div class="profile-view">
	<ProfileHeader {profile} introducesDocument={document !== null} {actions} />
	{#if sections}
		{@render sections()}
	{/if}
	{#if document}
		<section class="content" aria-label={m.profile_document_label({ name: profile.displayName })}>
			{#if designed}
				<div class="tools"><ReaderViewToggle bind:pressed={readerView} /></div>
			{/if}
			<ArticleDocument
				{document}
				{language}
				{resolveMedia}
				{describeMediaProblem}
				{resolveFormula}
				{readerView}
			/>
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
		border-block-start: var(--border-width-thin) solid var(--color-border);
	}

	.tools {
		justify-self: end;
	}
</style>
