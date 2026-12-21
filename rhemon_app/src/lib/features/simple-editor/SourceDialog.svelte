<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { untrack } from 'svelte';
	import { findCitableSource } from '#lib/features/documents/citations.ts';
	import type { CslItem, SourceId } from '#lib/features/documents/types.ts';
	import ActionButton from '#lib/features/studio/ui/ActionButton.svelte';
	import Dialog from '#lib/features/studio/ui/Dialog.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { getSimpleEditor } from './simple-editor.svelte.ts';
	import { createSourceItem } from './source-form.ts';
	import SourceFields from './SourceFields.svelte';

	interface Props {
		sourceId: SourceId | undefined;
	}

	let { sourceId }: Props = $props();

	const simple = getSimpleEditor();
	const formId = $props.id();

	const item = untrack(
		() =>
			(sourceId === undefined
				? undefined
				: findCitableSource(simple.session.document, sourceId)?.csl) ??
			createSourceItem('webpage', new Date())
	);

	let dialog: HTMLDialogElement | undefined = $state();
	let failed = $state(false);

	function save(changed: CslItem) {
		if (simple.saveSource(sourceId, changed) === undefined) failed = true;
		else dialog?.close();
	}
</script>

<Dialog
	bind:element={dialog}
	title={sourceId === undefined ? m.simple_sources_add() : m.simple_source_edit_title()}
	onclose={() => simple.closeDialog()}
>
	{#if failed}<p role="alert">{simple.problem ?? m.simple_source_not_saved()}</p>{/if}
	<SourceFields id={formId} {item} onsave={save} />
	{#snippet actions()}
		<ActionButton onclick={() => dialog?.close()}>{m.studio_action_cancel()}</ActionButton>
		<ActionButton type="submit" form={formId} primary>{m.simple_source_save()}</ActionButton>
	{/snippet}
</Dialog>
