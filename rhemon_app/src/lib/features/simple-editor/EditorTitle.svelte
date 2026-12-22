<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { getContentDirection } from '#lib/features/documents/content-language.ts';
	import { describeLanguage } from '#lib/features/studio/drafts/languages.ts';
	import { m } from '#lib/paraglide/messages.js';
	import SaveStatus from './SaveStatus.svelte';
	import { getSimpleEditor } from './simple-editor.svelte.ts';

	const { session } = getSimpleEditor();
	const { sync } = session;

	const kind = $derived.by(() => {
		const { target } = sync;
		if (target.kind === 'new' && target.translationSource) {
			return m.studio_drafts_translation({ language: describeLanguage(target.language) });
		}
		if (sync.status.kind === 'unchanged') return undefined;
		return target.kind === 'new' ? m.studio_drafts_kind_new() : m.studio_drafts_kind_article();
	});
</script>

<div class="editor-title">
	<p class="title" lang={session.language} dir={getContentDirection(session.language)}>
		{session.title.text.trim() || m.studio_untitled()}
	</p>
	<p class="state">
		{#if kind !== undefined}<span class="kind">{kind}</span>{/if}
		<SaveStatus />
	</p>
</div>

<style>
	.editor-title {
		display: grid;
		min-inline-size: 0;
		line-height: var(--line-height-snug);
	}

	.title,
	.kind {
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}

	.title {
		font-size: var(--font-size-sm);
		font-weight: var(--font-weight-semibold);
	}

	.state {
		display: flex;
		align-items: center;
		gap: var(--space-3);
		min-inline-size: 0;
		color: var(--color-text-muted);
		font-size: var(--font-size-meta);
	}

	@media (width < 48rem) {
		.kind {
			display: none;
		}
	}
</style>
