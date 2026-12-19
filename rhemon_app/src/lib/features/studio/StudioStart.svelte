<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import DraftList from './drafts/DraftList.svelte';
	import OpenArticleForm from './drafts/OpenArticleForm.svelte';
	import StudioPage from './shell/StudioPage.svelte';
	import ActionButton from './ui/ActionButton.svelte';
</script>

<StudioPage>
	<header>
		<h1>Studio</h1>
		<ActionButton primary onclick={() => void goto(resolve('/studio/drafts/new'))}>
			New article
		</ActionButton>
	</header>
	<DraftList />
	<OpenArticleForm />
</StudioPage>

<style>
	header {
		display: flex;
		align-items: center;
		justify-content: space-between;
	}
</style>
