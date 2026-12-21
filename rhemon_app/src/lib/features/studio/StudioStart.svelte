<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import DraftList from './drafts/DraftList.svelte';
	import OpenArticleForm from './drafts/OpenArticleForm.svelte';
	import StudioPage from './shell/StudioPage.svelte';
	import ActionButton from './ui/ActionButton.svelte';
</script>

<StudioPage>
	<header>
		<h1>{m.studio_menubar_product()}</h1>
		<div class="actions">
			<ActionButton onclick={() => void goto(resolve('/studio/drafts/profile'))}>
				{m.studio_menu_edit_profile()}
			</ActionButton>
			<ActionButton primary onclick={() => void goto(resolve('/studio/drafts/new'))}>
				{m.studio_menu_new_article()}
			</ActionButton>
		</div>
	</header>
	<DraftList />
	<OpenArticleForm />
</StudioPage>

<style>
	.actions {
		display: flex;
		gap: var(--studio-gap-3);
	}

	header {
		display: flex;
		align-items: center;
		justify-content: space-between;
	}
</style>
