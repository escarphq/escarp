<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { AssetId } from '#lib/features/documents/types.ts';
	import MediaDetails from '#lib/features/studio/panels/assets/library/MediaDetails.svelte';
	import MediaLibrary from '#lib/features/studio/panels/assets/library/MediaLibrary.svelte';
	import Dialog from '#lib/features/studio/ui/Dialog.svelte';
	import Segmented from '#lib/features/studio/ui/Segmented.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { getSimpleEditor } from './simple-editor.svelte.ts';

	type Collection = 'own' | 'public';

	const COLLECTIONS: readonly { value: Collection; label: string }[] = [
		{ value: 'own', label: m.studio_assets_own() },
		{ value: 'public', label: m.studio_assets_public() }
	];

	const simple = getSimpleEditor();
	const { session } = simple;

	let dialog: HTMLDialogElement | undefined = $state();
	let collection = $state<Collection>('own');
	let returnTo = $state<AssetId | undefined>();

	function closeDetails(id: AssetId) {
		returnTo = id;
		session.openMediaId = undefined;
	}
</script>

<Dialog
	bind:element={dialog}
	title={simple.dialog?.kind === 'replace-image'
		? m.simple_figure_replace()
		: m.studio_command_insert_image()}
	width="36rem"
	onclose={() => simple.closeDialog()}
>
	{#if session.openMediaId !== undefined}
		{@const id = session.openMediaId}
		{#key id}
			<div class="area"><MediaDetails {id} onback={() => closeDetails(id)} /></div>
		{/key}
	{:else}
		<Segmented
			label={m.studio_assets_show()}
			options={COLLECTIONS}
			value={collection}
			onchange={(next: Collection) => {
				returnTo = undefined;
				collection = next;
			}}
		/>
		{#key collection}
			<div class="area"><MediaLibrary owned={collection === 'own'} {returnTo} /></div>
		{/key}
	{/if}
</Dialog>

<style>
	.area {
		display: grid;
		block-size: min(28rem, 55dvh);
		min-block-size: 0;
		margin-inline: calc(-1 * var(--space-3));
	}
</style>
