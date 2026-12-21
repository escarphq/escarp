<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import { untrack } from 'svelte';
	import { findCitableSource } from '#lib/features/documents/citations.ts';
	import type { CslItem, SourceId } from '#lib/features/documents/types.ts';
	import { getStudioSession } from '../session/studio-session.svelte.ts';
	import ActionButton from '../ui/ActionButton.svelte';
	import Dialog from '../ui/Dialog.svelte';
	import { createSourceItem } from './source-form.ts';
	import SourceFields from './SourceFields.svelte';

	interface Props {
		sourceId: SourceId | undefined;
		onclose: () => void;
	}

	let { sourceId, onclose }: Props = $props();

	const session = getStudioSession();
	const formId = $props.id();

	const item = untrack(
		() =>
			(sourceId === undefined
				? undefined
				: findCitableSource(session.editor.store.committedDocument, sourceId)?.csl) ??
			createSourceItem('webpage', new Date())
	);

	let dialog: HTMLDialogElement | undefined = $state();
	let problem = $state<string | undefined>();

	function save(changed: CslItem) {
		if (session.sources.saveSource(sourceId, changed) === undefined) {
			problem = session.sources.problem ?? m.simple_source_not_saved();
			return;
		}
		dialog?.close();
	}
</script>

<Dialog
	bind:element={dialog}
	title={sourceId === undefined ? m.simple_sources_add() : m.simple_source_edit_title()}
	width="32rem"
	{onclose}
>
	<SourceFields id={formId} {item} onsave={save} />
	{#if problem}<p class="problem" role="alert">{problem}</p>{/if}
	{#snippet actions()}
		<ActionButton onclick={() => dialog?.close()}>{m.studio_action_cancel()}</ActionButton>
		<ActionButton type="submit" form={formId} primary>{m.simple_source_save()}</ActionButton>
	{/snippet}
</Dialog>

<style>
	.problem {
		color: var(--studio-danger);
	}
</style>
