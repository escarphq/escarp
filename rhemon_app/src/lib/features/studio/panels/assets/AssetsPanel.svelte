<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import type { AssetId } from '#lib/features/documents/types.ts';
	import { getStudioSession, type AssetsView } from '../../session/studio-session.svelte.ts';
	import Segmented from '../../ui/Segmented.svelte';
	import DocumentAssets from './DocumentAssets.svelte';
	import MediaChoiceBanner from './library/MediaChoiceBanner.svelte';
	import MediaDetails from './library/MediaDetails.svelte';
	import MediaLibrary from './library/MediaLibrary.svelte';

	const VIEWS: readonly { value: AssetsView; label: string }[] = [
		{ value: 'document', label: m.studio_inspector_tab_document() },
		{ value: 'own', label: m.studio_assets_own() },
		{ value: 'public', label: m.studio_assets_public() }
	];

	const session = getStudioSession();

	let returnTo = $state<AssetId | undefined>();

	function closeDetails(id: AssetId) {
		returnTo = id;
		session.openMediaId = undefined;
	}

	function changeView(view: AssetsView) {
		returnTo = undefined;
		session.assetsView = view;
	}
</script>

<div class="assets">
	{#if session.mediaChoice}
		<MediaChoiceBanner
			purpose={session.mediaChoice.purpose}
			oncancel={() => (session.mediaChoice = undefined)}
		/>
	{/if}
	<div class="view">
		{#if session.openMediaId !== undefined}
			{@const id = session.openMediaId}
			{#key id}
				<MediaDetails {id} onback={() => closeDetails(id)} />
			{/key}
		{:else}
			<div class="assets-panel">
				<div class="views">
					<Segmented
						label={m.studio_assets_show()}
						options={VIEWS}
						value={session.assetsView}
						onchange={(view: AssetsView) => changeView(view)}
					/>
				</div>
				{#if session.assetsView === 'document'}
					<DocumentAssets />
				{:else}
					{#key session.assetsView}
						<MediaLibrary owned={session.assetsView === 'own'} {returnTo} />
					{/key}
				{/if}
			</div>
		{/if}
	</div>
</div>

<style>
	.assets {
		display: flex;
		flex-direction: column;
		block-size: 100%;
		min-block-size: 0;
	}

	.view {
		flex: 1;
		min-block-size: 0;
	}

	.assets-panel {
		display: grid;
		grid-template-rows: auto minmax(0, 1fr);
		block-size: 100%;
	}

	.views {
		padding: var(--studio-gap-4);
	}
</style>
